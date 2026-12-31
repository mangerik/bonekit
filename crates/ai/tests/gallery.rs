//! `bonekit-ai gallery` against a server on this computer.
#![allow(clippy::disallowed_types)]

#[path = "../../../tests/own.rs"]
mod own;
#[path = "../../../tests/gallery/server.rs"]
mod server;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use aws_lc_rs::digest::{SHA256, digest};
use serde_json::{Value, json};
use server::Server;

fn sum(bytes: &[u8]) -> String {
    let sum = digest(&SHA256, bytes);
    sum.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

struct Trial {
    server: Server,
    settings: PathBuf,
}

impl Trial {
    fn new(name: &str) -> Trial {
        let settings = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("gallery")
            .join(name);
        let _ = own::remove(&settings);
        fs::create_dir_all(&settings).unwrap();
        let trial = Trial {
            server: Server::new(sum),
            settings,
        };
        trial.at(&trial.server.address);
        trial
    }

    fn at(&self, address: &str) {
        let settings = json!({ "gallery": address });
        fs::write(self.settings.join("settings.json"), settings.to_string()).unwrap();
    }

    fn all(&self, words: &[&str]) -> (bool, Vec<Value>) {
        let out = Command::new(env!("CARGO_BIN_EXE_bonekit-ai"))
            .arg("gallery")
            .args(words)
            .env("BONEKIT_AI_SETTINGS", &self.settings)
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let lines = text.lines().map(|l| serde_json::from_str(l).unwrap());
        (out.status.success(), lines.collect())
    }

    /// The last line, which has to be this event.
    fn ask(&self, words: &[&str], event: &str) -> Value {
        let (fine, mut lines) = self.all(words);
        let last = lines.pop().unwrap_or_default();
        assert_eq!(last["event"], event, "{last}");
        assert_eq!(fine, event != "error");
        last
    }

    fn fails(&self, words: &[&str]) -> String {
        let said = self.ask(words, "error");
        said["error"].as_str().unwrap().into()
    }

    fn piece(&self, name: &str) -> String {
        let piece = json!({ "name": name, "by": "Example", "link": null, "about": "", "licence": "CC0-1.0", "may_share": true,
            "made_from": null, "drawing": "<svg/>", "data": null, "where": "/a/folder/of/mine" });
        let file = self.settings.join("piece.json");
        fs::write(&file, piece.to_string()).unwrap();
        file.to_string_lossy().into()
    }

    fn mine(&self, words: &[&str]) -> Vec<Value> {
        self.ask(&[&["mine"], words].concat(), "mine")["pieces"]
            .as_array()
            .unwrap()
            .clone()
    }
}

fn jelly() -> Value {
    json!({ "id": "k3m9q2x7ab", "name": "Jelly", "kind": "ui" })
}

#[test]
fn the_list_is_asked_for_once_and_kept() {
    let t = Trial::new("list");
    // Nobody has looked yet, and nobody is asked.
    let said = t.ask(&["list", "--known"], "gallery");
    assert_eq!(
        (&said["pieces"], &said["made_at"]),
        (&json!([]), &Value::Null)
    );
    assert!(t.server.asked().is_empty());
    t.server
        .show(jelly(), &[("still.png", b"a picture".to_vec())], sum);
    // Neither a path out of the folder nor the same one twice.
    t.server
        .show(json!({ "id": "../../x", "name": "Bad" }), &[], sum);
    t.server.show(jelly(), &[], sum);
    let said = t.ask(&["list"], "gallery");
    assert_eq!(said["pieces"].as_array().unwrap().len(), 1);
    assert_eq!(said["pieces"][0]["name"], "Jelly");
    // The second time only whether it has changed.
    assert_eq!(t.ask(&["list"], "gallery"), said);
    let asked = t.server.world().asked[1].1.to_lowercase();
    assert!(asked.contains("if-none-match"), "{asked}");
    // Nothing about who asks.
    for word in ["user-agent", "cookie", "accept", "referer", "authorization"] {
        assert!(!asked.contains(word), "{asked}");
    }
    // Without a network the last one is still there.
    t.server.mood("page", Value::Null);
    assert_eq!(t.fails(&["list"]), "unreachable");
    assert_eq!(t.ask(&["list", "--known"], "gallery"), said);
}

#[test]
fn a_list_in_parts_is_read_whole_and_a_newer_one_not() {
    let t = Trial::new("parts");
    let part =
        |id: &str, more: Value| json!({ "version": 1, "more": more, "pieces": [{ "id": id }] });
    {
        let mut world = t.server.world();
        world.list = part("first", json!("/gallery/v1/list-2.json"));
        let second = part("second", json!("https://elsewhere.example/list-3.json"));
        world.files.insert(
            "/gallery/v1/list-2.json".into(),
            second.to_string().into_bytes(),
        );
    }
    let said = t.ask(&["list"], "gallery");
    assert_eq!(
        said["pieces"],
        json!([{ "id": "first" }, { "id": "second" }])
    );
    t.server.world().list["version"] = 2.into();
    assert_eq!(t.fails(&["list"]), "too_old");
    // Larger than any list may be.
    t.server.world().list = json!({ "version": 1, "pieces": [], "x": "x".repeat(2_000_000) });
    assert_eq!(t.fails(&["list"]), "wrong_file");
    // More pieces than anybody looks at, in parts that are each small enough.
    let many = |from: usize, n: usize, more: Value| {
        let pieces: Vec<Value> = (from..from + n)
            .map(|i| json!({ "id": format!("piece-{i}") }))
            .collect();
        json!({ "version": 1, "more": more, "pieces": pieces })
    };
    for (n, whole) in [(1000, true), (1001, false)] {
        let second = many(5000, 1000, Value::Null).to_string().into_bytes();
        {
            let mut world = t.server.world();
            world.list = many(0, n, json!("/gallery/v1/list-2.json"));
            world.files.insert("/gallery/v1/list-2.json".into(), second);
        }
        if whole {
            let said = t.ask(&["list"], "gallery");
            assert_eq!(said["pieces"].as_array().unwrap().len(), 2000);
        } else {
            assert_eq!(t.fails(&["list"]), "wrong_file");
        }
    }
}

#[test]
fn a_file_is_only_taken_when_it_is_the_one_that_was_promised() {
    let t = Trial::new("files");
    let whole = b"a picture".to_vec();
    t.server.show(jelly(), &[("still.png", whole.clone())], sum);
    t.server.show(
        json!({ "id": "other" }),
        &[("still.png", b"another".to_vec())],
        sum,
    );
    t.ask(&["list"], "gallery");
    let (fine, lines) = t.all(&["files", "still.png", "k3m9q2x7ab", "other", "nobody"]);
    assert!(fine);
    let one = |id: &str| lines.iter().find(|l| l["id"] == id).unwrap();
    assert_eq!(
        fs::read(one("k3m9q2x7ab")["path"].as_str().unwrap()).unwrap(),
        whole
    );
    assert_eq!(one("other")["event"], "file");
    assert_eq!(
        (&one("nobody")["event"], &one("nobody")["why"]),
        (&json!("no_file"), &json!("gone"))
    );
    // It is here now, so nobody is asked again.
    let before = t.server.asked().len();
    t.ask(&["files", "still.png", "k3m9q2x7ab"], "file");
    let known = ["files", "--known", "still.png"];
    t.ask(&[&known[..], &["k3m9q2x7ab"]].concat(), "file");
    assert_eq!(t.server.asked().len(), before);
    // Nor for one that is not here, as long as nobody has opened the gallery.
    let kept = fs::read(one("other")["path"].as_str().unwrap()).unwrap();
    fs::remove_file(one("other")["path"].as_str().unwrap()).unwrap();
    let said = t.ask(&[&known[..], &["other"]].concat(), "no_file");
    assert_eq!(said["why"], "not_here");
    assert_eq!(t.server.asked().len(), before);
    fs::write(one("other")["path"].as_str().unwrap(), kept).unwrap();
    // Changed on the disk, and another one at the address: neither is taken.
    fs::write(one("other")["path"].as_str().unwrap(), "changed").unwrap();
    let path = "/gallery/v1/files/other/still.png".to_string();
    t.server
        .world()
        .files
        .insert(path.clone(), b"changed".to_vec());
    assert_eq!(
        t.ask(&["files", "still.png", "other"], "no_file")["why"],
        "wrong_file"
    );
    t.server
        .world()
        .files
        .insert(path.clone(), b"much longer than promised".to_vec());
    assert_eq!(
        t.ask(&["files", "still.png", "other"], "no_file")["why"],
        "wrong_file"
    );
    t.server.world().files.remove(&path);
    assert_eq!(
        t.ask(&["files", "still.png", "other"], "no_file")["why"],
        "gone"
    );
    // A file that the editor has no use for.
    assert_eq!(
        t.ask(&["files", "web.zip", "k3m9q2x7ab"], "no_file")["why"],
        "wrong_file"
    );
    // What is in the gallery no more is taken away here too.
    let folder = t.settings.join("gallery/files/other");
    assert!(folder.exists());
    t.server.world().list["pieces"]
        .as_array_mut()
        .unwrap()
        .pop();
    t.ask(&["list"], "gallery");
    assert!(!folder.exists() && t.settings.join("gallery/files/k3m9q2x7ab").exists());
}

#[test]
fn what_is_sent_is_what_was_given_and_the_key_stays_here() {
    let t = Trial::new("send");
    let file = t.piece("Jelly");
    let sent = t.ask(&["send", &file], "sent");
    assert_eq!(
        (&sent["state"], &sent["name"]),
        (&json!("waiting"), &json!("Jelly"))
    );
    assert_eq!(sent["where"], "/a/folder/of/mine");
    let (first, head, body) = t.server.world().asked[0].clone();
    assert_eq!(first, "POST /api/gallery/v1/pieces");
    assert!(!head.to_lowercase().contains("user-agent") && !head.contains("Authorization"));
    let mut given: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let mut body: Value = serde_json::from_str(&body).unwrap();
    let hash = body.as_object_mut().unwrap().remove("key_hash").unwrap();
    given.as_object_mut().unwrap().remove("where");
    assert_eq!(body, given);
    // The key is in a file of this person alone, in no line and in no address, and fits the hash.
    let own = sent["own"].as_str().unwrap();
    let kept = t.settings.join(format!("shared/{own}.json"));
    let kept_text = fs::read_to_string(&kept).unwrap();
    let written: Value = serde_json::from_str(&kept_text).unwrap();
    let key = written["key"].as_str().unwrap();
    assert_eq!((key.len(), json!(sum(key.as_bytes()))), (43, hash));
    assert!(!sent.to_string().contains(key) && written["sent"].is_null());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&kept), mode(kept.parent().unwrap())), (0o600, 0o700));
    }
    // The same once more is the same piece, and something else is another one.
    assert_eq!(t.ask(&["send", &file], "sent")["id"], sent["id"]);
    assert_eq!(t.server.world().sent.len(), 1);
    assert_ne!(
        t.ask(&["send", &t.piece("Whale")], "sent")["id"],
        sent["id"]
    );
    assert_eq!(t.mine(&["--known"]).len(), 2);
    let link = t.ask(&["link", own], "link");
    let id = sent["id"].as_str().unwrap();
    assert_eq!(
        link["link"],
        format!("{}/gallery/mine/#{id}.{key}", t.server.address)
    );
}

#[test]
fn the_editor_says_it_without_a_file() {
    let t = Trial::new("line");
    let say = |line: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_bonekit-ai"))
            .args(["gallery", "send"])
            .env("BONEKIT_AI_SETTINGS", &t.settings)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        // The pipe stays open, as the one of the editor does.
        let mut pipe = child.stdin.take().unwrap();
        writeln!(pipe, "{line}").unwrap();
        let out = child.wait_with_output().unwrap();
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let text = fs::read_to_string(t.piece("Jelly")).unwrap();
    fs::remove_file(t.settings.join("piece.json")).unwrap();
    let said = say(&text);
    assert_eq!(
        (&said["event"], &said["name"]),
        (&json!("sent"), &json!("Jelly"))
    );
    assert_eq!(t.server.world().sent.len(), 1);
    assert_eq!(say("no piece")["error"], "bad_request");
    assert_eq!(t.server.world().sent.len(), 1);
}

#[test]
fn an_answer_that_got_lost_loses_nothing() {
    let t = Trial::new("lost");
    let file = t.piece("Jelly");
    t.server.mood("lose", Value::Null);
    assert_eq!(t.fails(&["send", &file]), "no_answer");
    let mine = t.mine(&[]);
    assert_eq!(
        (mine.len(), &mine[0]["state"], &mine[0]["id"]),
        (1, &Value::Null, &Value::Null)
    );
    t.server.mood("", Value::Null);
    let own = mine[0]["own"].as_str().unwrap();
    assert_eq!(t.ask(&["again", own], "sent")["state"], "waiting");
    assert_eq!(t.server.world().sent.len(), 1);
    // Another one is taken back without ever having heard of it.
    t.server.mood("lose", Value::Null);
    assert_eq!(t.fails(&["send", &t.piece("Whale")]), "no_answer");
    t.server.mood("", Value::Null);
    let whale = t
        .mine(&[])
        .into_iter()
        .find(|m| m["name"] == "Whale")
        .unwrap();
    t.ask(&["back", whale["own"].as_str().unwrap()], "taken_back");
    let states: Vec<_> = t
        .server
        .world()
        .sent
        .values()
        .map(|s| s["state"].clone())
        .collect();
    assert_eq!(states, ["waiting", "taken_back"]);
}

#[test]
fn a_key_stays_until_the_server_surely_has_nothing() {
    let t = Trial::new("key-stays");
    let file = t.piece("Jelly");
    t.server.mood("lose", Value::Null);
    assert_eq!(t.fails(&["send", &file]), "no_answer");
    let own = t.mine(&["--known"])[0]["own"].as_str().unwrap().to_string();
    let still = |after: &str| {
        let mine = t.mine(&["--known"]);
        assert_eq!((mine.len(), &mine[0]["own"]), (1, &json!(own)), "{after}");
    };
    // It has arrived. None of these says so, and none of them that it has not.
    for (word, status) in [
        ("busy", 503),
        ("too_many_requests", 429),
        ("queue_full", 503),
        ("closed", 503),
        ("too_old", 410),
        ("bad_request", 400),
        ("too_large", 413),
        ("key_used", 409),
        ("a_new_word", 500),
    ] {
        t.server.mood(word, json!({ "status": status }));
        for order in ["again", "back"] {
            assert_eq!(t.fails(&[order, &own]), word);
            still(&format!("{order}, {word}"));
        }
    }
    t.server.mood("busy", json!({ "status": 503 }));
    assert_eq!(t.fails(&["send", &file]), "busy");
    still("the same from the card");
    t.server.mood("page", Value::Null);
    assert_eq!(t.fails(&["again", &own]), "no_answer");
    still("a page of a hotel");
    // In the end its maker can take it back.
    t.server.mood("", Value::Null);
    assert_eq!(t.server.world().sent.len(), 1);
    t.ask(&["back", &own], "taken_back");
    let states: Vec<_> = t
        .server
        .world()
        .sent
        .values()
        .map(|s| s["state"].clone())
        .collect();
    assert_eq!(states, ["taken_back"]);
}

#[test]
fn a_key_goes_when_the_server_has_nothing_under_it() {
    for word in ["refused", "already_there"] {
        let t = Trial::new(&format!("key-goes-{word}"));
        t.server.mood("silent", json!(0));
        assert_eq!(t.fails(&["send", &t.piece("Jelly")]), "no_answer");
        let own = t.mine(&["--known"])[0]["own"].as_str().unwrap().to_string();
        t.server
            .mood(word, json!({ "status": 422, "why": "a reason" }));
        assert_eq!(t.fails(&["again", &own]), word);
        assert!(t.mine(&["--known"]).is_empty());
    }
}

#[test]
fn what_was_not_taken_leaves_nothing_behind() {
    let t = Trial::new("not-taken");
    let file = t.piece("Jelly");
    for (word, status) in [
        ("queue_full", 503),
        ("closed", 503),
        ("too_many_requests", 429),
        ("refused", 422),
        ("too_old", 410),
        ("busy", 503),
    ] {
        t.server.mood(
            word,
            json!({ "status": status, "retry_after": 3600, "why": "a reason" }),
        );
        let said = t.ask(&["send", &file], "error");
        assert_eq!(
            (&said["error"], &said["retry_after"], &said["why"]),
            (&json!(word), &json!(3600), &json!("a reason"))
        );
        assert!(t.mine(&["--known"]).is_empty(), "{word}");
    }
    // Nobody is there at all, so it was never sent.
    t.at("http://127.0.0.1:1");
    assert_eq!(t.fails(&["send", &file]), "unreachable");
    assert!(t.mine(&["--known"]).is_empty());
    assert_eq!(t.fails(&["send", "no such file"]), "bad_request");
}

#[test]
fn the_state_is_told_and_a_piece_can_be_taken_back() {
    let t = Trial::new("state");
    let sent = t.ask(&["send", &t.piece("Jelly")], "sent");
    let (own, id) = (sent["own"].as_str().unwrap(), sent["id"].as_str().unwrap());
    let set = |state: &str, told: Value| {
        let mut world = t.server.world();
        let one = world.sent.get_mut(id).unwrap();
        (one["state"], one["told"]) = (state.into(), told);
    };
    set(
        "shown",
        json!({ "address": "https://bonekit.com/gallery/x/" }),
    );
    assert_eq!(t.mine(&["--known"])[0]["state"], "waiting");
    let now = &t.mine(&[])[0];
    assert_eq!(
        (&now["state"], &now["address"]),
        (&json!("shown"), &json!("https://bonekit.com/gallery/x/"))
    );
    // Without a network it goes on saying what it heard last.
    t.server.mood("page", Value::Null);
    let said = t.ask(&["mine"], "mine");
    assert_eq!(
        (&said["asked"], &said["pieces"][0]["state"]),
        (&json!(false), &json!("shown"))
    );
    assert_eq!(t.fails(&["back", own]), "unreachable");
    assert_eq!(t.mine(&["--known"])[0]["state"], "shown");
    t.server.mood("", Value::Null);
    assert_eq!(t.ask(&["back", own], "taken_back")["state"], "taken_back");
    assert_eq!(t.server.world().sent[id]["state"], "taken_back");
    // Sent again, it is a new piece.
    let again = t.ask(&["send", &t.piece("Jelly")], "sent");
    assert_ne!(again["id"], sent["id"]);
    // Another server has another gallery, and never gets a key of this one.
    t.at("http://127.0.0.1:1");
    assert!(t.mine(&[]).is_empty());
    assert_eq!(t.fails(&["back", own]), "unknown");
}
