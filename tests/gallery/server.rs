//! A gallery on this computer for the tests of `bonekit-ai` and of the editor. It keeps what is sent in memory, listens
//! on 127.0.0.1 only, and shows what a test has put into it.
#![allow(dead_code, clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{Value, json};

#[derive(Default)]
pub struct World {
    pub list: Value,
    /// By their path.
    pub files: BTreeMap<String, Vec<u8>>,
    /// Each with `body` as it came, `state`, and what else is told.
    pub sent: BTreeMap<String, Value>,
    /// What came: the first line, the head and the body.
    pub asked: Vec<(String, String, String)>,
    /// How the next questions are answered: `lose` takes a piece in and says nothing, `silent` says nothing for this many
    /// seconds, `page` is the page of a hotel, and any other word is an error of the protocol.
    pub mood: Option<(String, Value)>,
}

pub struct Server {
    pub address: String,
    world: Arc<Mutex<World>>,
}

impl Server {
    /// `sum` is SHA-256 in small hex digits. The tests have it from the programs that they test.
    pub fn new(sum: fn(&[u8]) -> String) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let world = Arc::new(Mutex::new(World {
            list: json!({ "version": 1, "made_at": "2026-12-31T05:20:00Z", "sharing": true, "more": null, "pieces": [] }),
            ..World::default()
        }));
        let own = world.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let world = own.clone();
                std::thread::spawn(move || answer(stream, &world, sum));
            }
        });
        Server { address, world }
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap()
    }

    pub fn mood(&self, word: &str, more: Value) {
        self.world().mood = (!word.is_empty()).then(|| (word.into(), more));
    }

    /// Puts a piece into the gallery.
    pub fn show(&self, mut piece: Value, files: &[(&str, Vec<u8>)], sum: fn(&[u8]) -> String) {
        let mut world = self.world();
        let id = piece["id"].as_str().unwrap().to_string();
        for (name, bytes) in files {
            piece["files"][name] = json!({ "bytes": bytes.len(), "sha256": sum(bytes) });
            let path = format!("/gallery/v1/files/{id}/{name}");
            world.files.insert(path, bytes.clone());
        }
        world.list["pieces"].as_array_mut().unwrap().push(piece);
    }

    pub fn asked(&self) -> Vec<String> {
        self.world().asked.iter().map(|a| a.0.clone()).collect()
    }
}

fn answer(stream: TcpStream, world: &Mutex<World>, sum: fn(&[u8]) -> String) {
    let mut from = BufReader::new(stream.try_clone().unwrap());
    let (mut first, mut head) = (String::new(), String::new());
    if from.read_line(&mut first).is_err() || first.is_empty() {
        return;
    }
    loop {
        let mut line = String::new();
        if from.read_line(&mut line).is_err() || line.trim().is_empty() {
            break;
        }
        head += &line;
    }
    let get = |name: &str| {
        let lines = head.lines().filter_map(|l| l.split_once(':'));
        let mut lines = lines.filter(|(n, _)| n.eq_ignore_ascii_case(name));
        lines.next().map(|(_, v)| v.trim().to_string())
    };
    let long = get("content-length")
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; long];
    if from.read_exact(&mut body).is_err() {
        return;
    }
    let body = String::from_utf8(body).unwrap();
    let first = first.trim_end().trim_end_matches(" HTTP/1.1").to_string();
    let (method, path) = first.split_once(' ').unwrap();
    let mut world = world.lock().unwrap();
    world
        .asked
        .push((first.clone(), head.clone(), body.clone()));
    let mood = world.mood.clone();
    let mood = mood.as_ref().map(|(word, more)| (&word[..], more));
    let ours = path.starts_with("/api/");
    let (status, more, text) = match mood {
        Some(("silent", seconds)) => {
            let seconds = seconds.as_u64().unwrap();
            drop(world);
            std::thread::sleep(Duration::from_secs(seconds));
            return;
        }
        Some(("page", _)) => (
            200,
            String::new(),
            b"<html>Welcome to our hotel</html>".to_vec(),
        ),
        Some((word, said)) if word != "lose" => {
            let mut said = said.clone();
            let status = said["status"].as_u64().unwrap_or(503) as u16;
            said["error"] = word.into();
            said["error_description"] = "What the server says.".into();
            let wait = said["retry_after"].as_u64();
            let wait = wait.map_or(String::new(), |n| format!("Retry-After: {n}\r\n"));
            (
                status,
                format!("Bonekit-Error: 1\r\n{wait}"),
                said.to_string().into_bytes(),
            )
        }
        lose => {
            let key =
                get("authorization").and_then(|a| a.strip_prefix("Bearer ").map(str::to_string));
            let said = match ours {
                true => piece(&mut world, method, path, key.as_deref(), &body, sum),
                false => file(&world, path, get("if-none-match").as_deref(), sum),
            };
            if lose.is_some() && method == "POST" {
                return;
            }
            said
        }
    };
    drop(world);
    let mut to = stream;
    let head = format!(
        "HTTP/1.1 {status} Said\r\nContent-Length: {}\r\nConnection: close\r\n{more}\r\n",
        text.len()
    );
    let _ = to
        .write_all(head.as_bytes())
        .and_then(|()| to.write_all(&text));
}

type Said = (u16, String, Vec<u8>);

fn wrong(status: u16, error: &str) -> Said {
    let said = json!({ "error": error, "error_description": "What the server says." });
    (
        status,
        "Bonekit-Error: 1\r\n".into(),
        said.to_string().into_bytes(),
    )
}

fn file(world: &World, path: &str, tag: Option<&str>, sum: fn(&[u8]) -> String) -> Said {
    let bytes = match path {
        "/gallery/v1/list.json" => Some(world.list.to_string().into_bytes()),
        _ => world.files.get(path).cloned(),
    };
    let Some(bytes) = bytes else {
        return (404, String::new(), b"not here".to_vec());
    };
    let own = format!("\"{}\"", &sum(&bytes)[..16]);
    match tag == Some(&own) {
        true => (304, format!("ETag: {own}\r\n"), vec![]),
        false => (200, format!("ETag: {own}\r\n"), bytes),
    }
}

fn piece(
    world: &mut World,
    method: &str,
    path: &str,
    key: Option<&str>,
    body: &str,
    sum: fn(&[u8]) -> String,
) -> Said {
    let told = |id: &str, one: &Value| {
        let mut out = json!({ "id": id, "state": one["state"], "sent_at": "2026-12-31T05:20:00Z" });
        for (name, value) in one["told"].as_object().into_iter().flatten() {
            out[name] = value.clone();
        }
        (200, String::new(), out.to_string().into_bytes())
    };
    let path = path.strip_prefix("/api/gallery/v1/pieces").unwrap();
    if method == "POST" && path.is_empty() {
        let body: Value = serde_json::from_str(body).unwrap();
        let same = world
            .sent
            .iter()
            .find(|(_, one)| one["body"]["key_hash"] == body["key_hash"]);
        if let Some((id, one)) = same {
            return match one["body"] == body {
                true => told(id, one),
                false => wrong(409, "key_used"),
            };
        }
        let id = format!("piece{:05}", world.sent.len());
        let one = json!({ "body": body, "state": "waiting" });
        world.sent.insert(id.clone(), one);
        return told(&id, &world.sent[&id]);
    }
    let id = path.trim_start_matches('/');
    let own = sum(key.unwrap_or_default().as_bytes());
    let Some(one) = world
        .sent
        .get_mut(id)
        .filter(|one| one["body"]["key_hash"] == own)
    else {
        return wrong(404, "unknown");
    };
    if method == "DELETE" {
        one["state"] = "taken_back".into();
        one["told"] = Value::Null;
    }
    told(id, one)
}
