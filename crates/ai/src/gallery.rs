//! The pieces that people have shared: what there is, the files of one, sending one, and what became of those that were
//! sent from this computer.
//!
//! Nothing here is asked before the editor asks for it, and nothing about the person or the computer goes along. What
//! comes is held against the size and the SHA-256 in the list, and is only written down. Whoever reads it treats it as
//! something that a stranger has written.

use std::collections::BTreeSet;
use std::fs::{File, create_dir_all, read, read_dir, remove_dir_all, remove_file, rename, write};
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use aws_lc_rs::digest::{SHA256, digest};
use serde_json::{Value, json};

use crate::gateway::{Answer, Gateway, answer, fail, limit, unreachable};
use crate::store::Store;
use crate::{random, say};

/// The contract that this program speaks.
const VERSION: u64 = 1;
const LIST: &str = "/gallery/v1/list.json";
const PIECES: &str = "/api/gallery/v1/pieces";
/// What the server says only when it has nothing under this key. It looks for the key before it says the first two.
const NOT_THERE: [&str; 3] = ["refused", "already_there", "unknown"];
const MOST_LIST: u64 = 2_000_000;
const MOST_PARTS: usize = 20;
/// So many pieces at once. The gallery is looked at by people, so a longer list is no gallery.
const MOST_PIECES: usize = 2_000;
/// Of a whole piece on its way to the server.
const MOST_SENT: usize = 2_750_000;
/// What the editor may ask for, and how large it can be.
const FILES: [(&str, u64); 3] = [
    ("still.png", 1_000_000),
    ("piece.bonekit", 8_000_000),
    ("source.json", 2_750_000),
];

pub struct Gallery {
    store: Store,
    gateway: Gateway,
}

fn hex(bytes: &[u8]) -> String {
    let sum = digest(&SHA256, bytes);
    sum.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// It becomes a part of an address and the name of a folder.
fn is_id(id: &str) -> bool {
    let fine = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    (4..=40).contains(&id.len()) && id.bytes().all(fine)
}

fn cannot_keep(_: std::io::Error) -> Value {
    fail(
        "cannot_keep",
        "This cannot be written down on this computer.",
    )
}

fn is(error: &Value, name: &str) -> bool {
    error["error"] == name
}

/// Whole or not at all, whatever ends this program.
fn put(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut new = file.as_os_str().to_owned();
    new.push(format!(
        ".{}-{:?}.new",
        std::process::id(),
        std::thread::current().id()
    ));
    let new = PathBuf::from(new);
    write(&new, bytes)?;
    rename(&new, file)
}

impl Gallery {
    pub fn new() -> Result<Gallery, Value> {
        let closed = || fail("not_available", "There is no gallery yet.");
        let store = Store::new().ok_or_else(closed)?;
        let gateway = Gateway::new(&store.gallery().ok_or_else(closed)?)?;
        Ok(Gallery { store, gateway })
    }

    /// The status, the tag and what came with a 200, at most so many bytes.
    fn get(
        &self,
        path: &str,
        tag: Option<&str>,
        most: u64,
    ) -> Result<(u16, String, Vec<u8>), Value> {
        let mut request = self
            .gateway
            .agent
            .get(format!("{}{path}", self.gateway.address));
        if let Some(tag) = tag {
            request = request.header("If-None-Match", tag);
        }
        let got = limit(request, 60).call().map_err(|_| unreachable())?;
        let status = got.status().as_u16();
        let tag = got.headers().get("etag").and_then(|t| t.to_str().ok());
        let tag = tag.unwrap_or_default().to_string();
        let mut bytes = vec![];
        // How long the page is that says no does not matter.
        if status != 200 {
            return Ok((status, tag, bytes));
        }
        let large = || fail("wrong_file", "What came is larger than it may be.");
        // Nothing is read of what says itself that it is too large.
        if got.body().content_length().is_some_and(|n| n > most) {
            return Err(large());
        }
        let mut body = got.into_body().into_reader().take(most + 1);
        body.read_to_end(&mut bytes).map_err(|_| unreachable())?;
        match bytes.len() as u64 > most {
            true => Err(large()),
            false => Ok((status, tag, bytes)),
        }
    }

    fn kept(&self) -> Value {
        let text = read(self.store.pieces.join("list.json"));
        let kept = text.ok().and_then(|t| serde_json::from_slice(&t).ok());
        kept.unwrap_or_default()
    }

    /// What is shown, or with `known` what was shown when somebody looked last, without the network.
    pub fn list(&self, known: bool) -> Result<(), Value> {
        let mut kept = self.kept();
        // A list from another server, as in a test, is no list of this one.
        if kept["from"] != self.gateway.address {
            kept = Value::Null;
        }
        if !known {
            let tag = kept["etag"].as_str().filter(|t| !t.is_empty());
            let (status, tag, text) = self.get(LIST, tag, MOST_LIST)?;
            if status != 304 {
                let list = self.whole(status, &text)?;
                kept = json!({ "from": self.gateway.address, "etag": tag, "list": list });
                create_dir_all(&self.store.pieces).map_err(cannot_keep)?;
                let file = self.store.pieces.join("list.json");
                put(&file, kept.to_string().as_bytes()).map_err(cannot_keep)?;
                self.tidy(&kept["list"]);
            }
        }
        let list = &kept["list"];
        say(
            "gallery",
            json!({ "made_at": list["made_at"], "sharing": list["sharing"] != false, "pieces": list["pieces"].as_array().cloned().unwrap_or_default() }),
        );
        Ok(())
    }

    /// Reads one list and those that go on from it.
    fn whole(&self, status: u16, text: &[u8]) -> Answer {
        let one = |status: u16, text: &[u8]| -> Answer {
            let list: Option<Value> = serde_json::from_slice(text).ok();
            let list = list.filter(|l| status == 200 && l["pieces"].is_array());
            let list = list.ok_or_else(unreachable)?;
            match list["version"].as_u64() {
                Some(VERSION) => Ok(list),
                _ => Err(fail(
                    "too_old",
                    "A newer version of Bonekit is needed for this.",
                )),
            }
        };
        let mut list = one(status, text)?;
        let mut pieces = vec![];
        let mut next = list.clone();
        for _ in 0..MOST_PARTS {
            pieces.append(next["pieces"].as_array_mut().unwrap_or(&mut vec![]));
            if pieces.len() > MOST_PIECES {
                return Err(fail("wrong_file", "What came is larger than it may be."));
            }
            let more = next["more"].as_str().and_then(|m| {
                let n = m.strip_prefix("/gallery/v1/list-")?.strip_suffix(".json")?;
                n.parse::<u16>().ok()
            });
            let Some(n) = more else { break };
            let (status, _, text) =
                self.get(&format!("/gallery/v1/list-{n}.json"), None, MOST_LIST)?;
            next = one(status, &text)?;
        }
        let mut seen = BTreeSet::new();
        pieces.retain(|p| {
            p["id"]
                .as_str()
                .is_some_and(|id| is_id(id) && seen.insert(id.to_string()))
        });
        list["pieces"] = pieces.into();
        Ok(list)
    }

    /// Takes away the files of what is in the gallery no more.
    fn tidy(&self, list: &Value) {
        let pieces = list["pieces"].as_array().into_iter().flatten();
        let ids: BTreeSet<&str> = pieces.filter_map(|p| p["id"].as_str()).collect();
        for old in read_dir(self.store.pieces.join("files"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = old.file_name().to_string_lossy().into_owned();
            let own = is_id(&name) && old.file_type().is_ok_and(|t| t.is_dir());
            if own && !ids.contains(&name[..]) {
                let _ = remove_dir_all(old.path());
            }
        }
    }

    /// One file of each of these pieces: a line `file` with its path, or `no_file` with the reason.
    /// With `known` nobody is asked for one that is not here.
    pub fn files(&self, name: &str, ids: &[&str], known: bool) -> Result<(), Value> {
        let kept = self.kept();
        let left = Mutex::new(ids.iter());
        let lost = Mutex::new(None);
        std::thread::scope(|all| {
            for _ in 0..ids.len().min(4) {
                all.spawn(|| {
                    while let Some(id) = left.lock().ok().and_then(|mut l| l.next().copied()) {
                        match self.file(&kept["list"], name, id, known) {
                            Ok(path) => {
                                say("file", json!({ "id": id, "name": name, "path": path }))
                            }
                            Err(why) if is(&why, "unreachable") => {
                                // Nor will the others come.
                                if let Ok(mut lost) = lost.lock() {
                                    *lost = Some(why);
                                }
                                break;
                            }
                            Err(why) => say(
                                "no_file",
                                json!({ "id": id, "name": name, "why": why["error"] }),
                            ),
                        };
                    }
                });
            }
        });
        match lost.into_inner().ok().flatten() {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    fn file(&self, list: &Value, name: &str, id: &str, known: bool) -> Result<PathBuf, Value> {
        let gone = || fail("gone", "This piece is no longer in the gallery.");
        let wrong = || fail("wrong_file", "What came is not what the list promises.");
        let most = FILES.iter().find(|f| f.0 == name).ok_or_else(wrong)?;
        let piece = list["pieces"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["id"] == id);
        let piece = piece.filter(|_| is_id(id)).ok_or_else(gone)?;
        let said = &piece["files"][name];
        let (Some(bytes), Some(sum)) = (said["bytes"].as_u64(), said["sha256"].as_str()) else {
            return Err(wrong());
        };
        if bytes > most.1 {
            return Err(wrong());
        }
        let folder = self.store.pieces.join("files").join(id);
        let path = folder.join(name);
        let is_it = |b: &[u8]| b.len() as u64 == bytes && hex(b) == sum;
        let here = path.metadata().is_ok_and(|m| m.len() == bytes);
        if here && read(&path).is_ok_and(|b| is_it(&b)) {
            return Ok(path);
        }
        if known {
            return Err(fail("not_here", "This is not on this computer yet."));
        }
        let (status, _, got) = self.get(&format!("/gallery/v1/files/{id}/{name}"), None, bytes)?;
        match status {
            200 if is_it(&got) => {}
            404 | 410 => return Err(gone()),
            200 => return Err(wrong()),
            _ => return Err(unreachable()),
        }
        create_dir_all(&folder).map_err(cannot_keep)?;
        put(&path, &got).map_err(cannot_keep)?;
        Ok(path)
    }

    // --- what was sent from here ---

    fn folder(&self) -> PathBuf {
        self.store.folder("shared")
    }

    /// Two windows would else send the same piece under two keys.
    fn alone(&self) -> Result<File, Value> {
        self.store.make("shared").map_err(cannot_keep)?;
        let lock = self.folder().join("lock");
        let lock = crate::store::private()
            .create(true)
            .open(lock)
            .map_err(cannot_keep)?;
        match lock.try_lock() {
            Ok(()) => Ok(lock),
            Err(_) => Err(fail(
                "already_sending",
                "Another piece is on its way right now.",
            )),
        }
    }

    fn mine(&self) -> Vec<Mine> {
        let all = read_dir(self.folder()).into_iter().flatten().flatten();
        let all = all.filter(|f| f.path().extension().is_some_and(|e| e == "json"));
        let all = all.filter_map(|f| serde_json::from_slice(&read(f.path()).ok()?).ok());
        let mut all: Vec<Mine> = all.map(Mine).filter(|m| !m.own().is_empty()).collect();
        all.retain(|m| m.0["to"] == self.gateway.address);
        all.sort_by_key(|m| std::cmp::Reverse(m.0["began"].as_u64()));
        all
    }

    fn one(&self, own: &str) -> Result<Mine, Value> {
        let one = self.mine().into_iter().find(|m| m.own() == own);
        one.ok_or_else(|| fail("unknown", "This piece was not sent from this computer."))
    }

    fn keep(&self, mine: &Mine) -> Result<(), Value> {
        let file = format!("shared/{}.json", mine.own());
        self.store
            .keep_private(&file, &mine.0.to_string())
            .map_err(cannot_keep)
    }

    fn drop(&self, mine: &Mine) {
        let _ = remove_file(self.folder().join(format!("{}.json", mine.own())));
    }

    /// Sends what stands in this file: the body of the protocol without `key_hash`. `where` in it is for this computer
    /// alone and stays here. The same piece once more goes out under the same key, so it is never there twice.
    ///
    /// Without a file it is the first line that comes in, so that nothing lies around on the disk.
    pub fn send(&self, file: Option<&Path>) -> Result<(), Value> {
        let bad = || fail("bad_request", "There is nothing to send in this file.");
        let text = match file {
            Some(file) => read(file).ok(),
            None => {
                let mut line = vec![];
                let mut comes = std::io::stdin().lock().take(2 * MOST_SENT as u64);
                comes.read_until(b'\n', &mut line).ok().map(|_| line)
            }
        };
        let body = text.and_then(|t| serde_json::from_slice(&t).ok());
        let mut body: Value = body.ok_or_else(bad)?;
        let fields = body.as_object_mut().ok_or_else(bad)?;
        let place = fields.remove("where").unwrap_or_default();
        let _alone = self.alone()?;
        let sum = hex(body.to_string().as_bytes());
        let over = ["refused", "taken_back", "expired"];
        let before = self
            .mine()
            .into_iter()
            .find(|m| m.0["sum"] == sum && !over.iter().any(|s| m.0["state"] == *s));
        let mut mine = match before {
            Some(mut mine) => {
                mine.0["sent"] = body.clone();
                mine
            }
            None => self.fresh(&body, &sum, &place),
        };
        let said = match self.deliver(&mut mine) {
            Err(why) if is(&why, "key_used") => {
                mine = self.fresh(&body, &sum, &place);
                self.deliver(&mut mine)
            }
            said => said,
        };
        said.map(|()| {
            say("sent", mine.shown());
        })
    }

    fn fresh(&self, body: &Value, sum: &str, place: &Value) -> Mine {
        let key = base64(&random::<32>());
        let began = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let began = began.map_or(0, |d| d.as_secs());
        Mine(
            json!({ "key": key, "to": self.gateway.address, "sum": sum, "name": body["name"], "where": place, "began": began, "sent": body }),
        )
    }

    /// Once more, after an answer that never came.
    pub fn again(&self, own: &str) -> Result<(), Value> {
        let _alone = self.alone()?;
        let mut mine = self.one(own)?;
        if mine.id().is_none() {
            self.deliver(&mut mine)?;
        }
        say("sent", mine.shown());
        Ok(())
    }

    /// Writes it down first, with its key: whatever happens on the way, it can be sent again and taken back.
    fn deliver(&self, mine: &mut Mine) -> Result<(), Value> {
        let mut body = mine.0["sent"].clone();
        body["key_hash"] = hex(mine.key().as_bytes()).into();
        let text = body.to_string();
        if text.len() > MOST_SENT {
            return Err(fail("too_large", "This is too large."));
        }
        // One that was written down before may have arrived, whatever is said about this sending.
        let before = self.folder().join(format!("{}.json", mine.own())).exists();
        self.keep(mine)?;
        let request = self
            .gateway
            .agent
            .post(format!("{}{PIECES}", self.gateway.address));
        let request = limit(request, 120)
            .header("Content-Type", "application/json")
            .send(text);
        let left = request.as_ref().err().is_none_or(has_left);
        let said = answer(request).and_then(|said| match said["id"].as_str() {
            Some(id) if is_id(id) => Ok(said),
            _ => Err(unreachable()),
        });
        match said {
            Ok(said) => {
                mine.heard(&said);
                if let Some(all) = mine.0.as_object_mut() {
                    all.remove("sent");
                }
                self.keep(mine)
            }
            // It may be there or not. Only asking the same once more tells.
            Err(_) if mine.id().is_none() && (left || before) && is_lost(&said) => {
                Err(fail("no_answer", "bonekit.com has not answered."))
            }
            Err(why) => {
                // The key goes only when the server surely has nothing under it: else nobody could take the piece back.
                let gone = NOT_THERE.iter().any(|n| is(&why, n));
                if mine.id().is_none() && (gone || !before) {
                    self.drop(mine);
                }
                Err(why)
            }
        }
    }

    /// What became of the pieces of this computer. With `known` what was heard last, without the network.
    pub fn states(&self, known: bool) -> Result<(), Value> {
        let mut lost = known;
        let mut all = vec![];
        for mut mine in self.mine() {
            let over = ["refused", "taken_back", "expired"];
            let asks = !lost && !over.iter().any(|s| mine.0["state"] == *s);
            if let Some(id) = mine.id().filter(|_| asks) {
                match self
                    .gateway
                    .get(&format!("{PIECES}/{id}"), mine.key(), None)
                {
                    Ok(said) => {
                        mine.heard(&said);
                        self.keep(&mine)?;
                    }
                    Err(why) => lost = is(&why, "unreachable"),
                }
            }
            all.push(mine.shown());
        }
        say("mine", json!({ "asked": !lost, "pieces": all }));
        Ok(())
    }

    /// Takes a piece out of the gallery, or out of the queue.
    pub fn back(&self, own: &str) -> Result<(), Value> {
        let _alone = self.alone()?;
        let mut mine = self.one(own)?;
        if mine.id().is_none() {
            // Whether it is there, and under which id, only the same sending tells.
            match self.deliver(&mut mine) {
                Err(why) if !NOT_THERE.iter().any(|n| is(&why, n)) => return Err(why),
                _ => {}
            }
        }
        if let Some(id) = mine.id() {
            let request = self
                .gateway
                .agent
                .delete(format!("{}{PIECES}/{id}", self.gateway.address));
            let request = request.header("Authorization", format!("Bearer {}", mine.key()));
            match answer(limit(request, 60).call()) {
                Err(why) if !is(&why, "unknown") => return Err(why),
                _ => {}
            }
        }
        mine.0["state"] = "taken_back".into();
        if mine.id().is_some() {
            self.keep(&mine)?;
        }
        say("taken_back", mine.shown());
        Ok(())
    }

    /// The page that shows the state and takes back, for another computer. Whoever has it can do that.
    pub fn link(&self, own: &str) -> Result<(), Value> {
        let mine = self.one(own)?;
        let id = mine
            .id()
            .ok_or_else(|| fail("no_answer", "bonekit.com has not answered."))?;
        let link = format!("{}/gallery/mine/#{id}.{}", self.gateway.address, mine.key());
        say("link", json!({ "own": own, "link": link }));
        Ok(())
    }
}

/// Whether the server may have got it. When not even the line stood, it has not.
fn has_left(why: &ureq::Error) -> bool {
    use std::io::ErrorKind::{ConnectionRefused, HostUnreachable, NetworkUnreachable};
    match why {
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Tls(_) => false,
        ureq::Error::Timeout(ureq::Timeout::Resolve | ureq::Timeout::Connect) => false,
        ureq::Error::Io(e) => {
            ![ConnectionRefused, HostUnreachable, NetworkUnreachable].contains(&e.kind())
        }
        _ => true,
    }
}

fn is_lost(said: &Answer) -> bool {
    said.as_ref().is_err_and(|why| is(why, "unreachable"))
}

/// 43 signs for 32 bytes, as they may stand in an address.
fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let n = three.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for i in 0..=three.len() {
            out.push(char::from(SIGNS[(n >> (18 - 6 * i)) as usize & 63]));
        }
    }
    out
}

/// A piece that was sent from here, as it is written down.
struct Mine(Value);

impl Mine {
    fn key(&self) -> &str {
        self.0["key"].as_str().unwrap_or_default()
    }

    /// Its name on this computer. It says nothing about the key.
    fn own(&self) -> String {
        match self.key() {
            "" => String::new(),
            key => hex(key.as_bytes())[..16].into(),
        }
    }

    fn id(&self) -> Option<&str> {
        self.0["id"].as_str().filter(|id| is_id(id))
    }

    fn heard(&mut self, said: &Value) {
        for word in [
            "id", "state", "sent_at", "shown_at", "address", "reason", "gone_at",
        ] {
            if said[word].is_string() {
                self.0[word] = said[word].clone();
            }
        }
    }

    /// Without the key. `state` is null as long as nobody knows whether it has arrived.
    fn shown(&self) -> Value {
        let mut out = json!({ "own": self.own() });
        for word in [
            "id", "name", "where", "state", "sent_at", "shown_at", "address", "reason",
        ] {
            out[word] = self.0[word].clone();
        }
        out
    }
}

#[test]
fn a_key_is_written_as_everybody_writes_it() {
    let all: Vec<u8> = (0..32).collect();
    let key = base64(&all);
    assert_eq!(key, "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8");
    assert_eq!(base64(&[255, 254]), "__4");
    assert_eq!(hex(b"abc")[..16], *"ba7816bf8f01cfea");
}

#[test]
fn only_plain_words_become_a_path() {
    for good in ["kirana", "k3m9q2x7ab", "snail-slider"] {
        assert!(is_id(good), "{good}");
    }
    for bad in [
        "",
        "abc",
        "../secret",
        "a/b/c/d",
        "UPPER",
        "with space",
        "a.b.c.d",
        &"a".repeat(41),
    ] {
        assert!(!is_id(bad), "{bad}");
    }
}
