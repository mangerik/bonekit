//! The address on this computer that the agent takes for the maker of the model.

// The rest of Bonekit opens no network, see clippy.toml. This program is there to do it.
#![allow(clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json, value::RawValue};

use crate::gateway::{Gateway, fail, seconds, unreachable};
use crate::say;

const HEAD: usize = 64 * 1024;
/// An agent sends the whole chat with all its pictures each time, which was up to 10 MB in trials.
const BODY: usize = 64 * 1024 * 1024;

pub struct Local {
    pub gateway: Gateway,
    pub run_token: String,
    /// What the agent shows in place of a key.
    pub secret: String,
    /// The model reads from its cache what stands in the requests as it stood before.
    pub steady: bool,
}

pub fn serve(listener: TcpListener, local: Local) {
    let local = Arc::new(local);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let local = local.clone();
            std::thread::spawn(move || {
                // It fails when the agent has gone away. Then there is nobody to tell.
                let _ = local.answer(stream);
            });
        }
    });
}

struct Request {
    path: String,
    headers: Vec<(String, Vec<u8>)>,
    body: Vec<u8>,
}

/// A status, and the object with the error.
type Refusal = (u16, Value);

impl Local {
    fn answer(&self, mut stream: TcpStream) -> std::io::Result<()> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(60)))?;
        let request = match self.read(&mut stream)? {
            Ok(mut request) => {
                if self.steady
                    && let Some(body) = steady(&request.body)
                {
                    request.body = body;
                }
                request
            }
            Err((status, error)) => return refuse(&mut stream, status, error),
        };
        // Of what the agent says about itself only this goes on. Its key is the secret of this address.
        let headers: Vec<_> = request
            .headers
            .into_iter()
            .filter(|(name, _)| goes_up(name))
            .collect();
        let called = self
            .gateway
            .model(&request.path, &self.run_token, &headers, &request.body);
        let Ok(response) = called else {
            say("call", json!({ "status": null, "error": "unreachable" }));
            return refuse(&mut stream, 502, unreachable());
        };
        let (head, body) = response.into_parts();
        let header = |name| head.headers.get(name).and_then(|v| v.to_str().ok());
        let mut top = format!("HTTP/1.1 {} \r\n", head.status.as_u16()).into_bytes();
        for (name, value) in head
            .headers
            .iter()
            .filter(|(name, _)| goes_down(name.as_str()))
        {
            top.extend([name.as_str().as_bytes(), b": ", value.as_bytes(), b"\r\n"].concat());
        }
        top.extend(b"Connection: close\r\nTransfer-Encoding: chunked\r\n\r\n");
        stream.write_all(&top)?;

        let mut said = Cap::default();
        said.line(&format!(
            "Bonekit-Credits-Left: {}",
            header("bonekit-credits-left").unwrap_or("")
        ));
        said.line(&format!(
            "Bonekit-Closing: {}",
            header("bonekit-closing").unwrap_or("")
        ));
        let is_stream = header("content-type").is_some_and(|t| t.starts_with("text/event-stream"));
        let mut from = body.into_reader();
        let (mut piece, mut end) = (vec![0; 16 * 1024], Vec::new());
        let whole = loop {
            match from.read(&mut piece) {
                Ok(0) => break true,
                Ok(n) => {
                    stream.write_all(
                        &[format!("{n:x}\r\n").as_bytes(), &piece[..n], b"\r\n"].concat(),
                    )?;
                    end.extend(&piece[..n]);
                    end.drain(..end.len().saturating_sub(200));
                }
                Err(_) => break false,
            }
        };
        if whole && is_stream {
            // No model can write such a line: what it says stands behind "data:", on one line.
            for line in String::from_utf8_lossy(&end)
                .lines()
                .filter_map(|l| l.strip_prefix(": "))
            {
                said.line(line);
            }
        }
        let error = if whole {
            header("bonekit-error")
        } else {
            Some("broken_off")
        };
        say(
            "call",
            json!({ "status": head.status.as_u16(), "error": error, "retry_after": seconds(&head.headers), "credits_left": said.left, "closing": said.closing }),
        );
        // Without this last piece the agent sees that the stream has broken off.
        if whole {
            stream.write_all(b"0\r\n\r\n")
        } else {
            Ok(())
        }
    }

    /// The outer error: the connection is broken.
    fn read(&self, stream: &mut TcpStream) -> std::io::Result<Result<Request, Refusal>> {
        let bad = |status, text| Ok(Err((status, fail("bad_request", text))));
        let (mut bytes, mut piece) = (Vec::new(), [0; 4096]);
        let (end, path, headers) = loop {
            let n = stream.read(&mut piece)?;
            if n == 0 || bytes.len() > HEAD {
                return bad(400, "This is not a request.");
            }
            bytes.extend(&piece[..n]);
            let mut headers = [httparse::EMPTY_HEADER; 100];
            let mut request = httparse::Request::new(&mut headers);
            match request.parse(&bytes) {
                Ok(httparse::Status::Partial) => continue,
                Ok(httparse::Status::Complete(end)) => {
                    let headers = request.headers.iter();
                    let headers: Vec<_> = headers
                        .map(|h| (h.name.to_ascii_lowercase(), h.value.to_vec()))
                        .collect();
                    // Before anything else, also before the rest is read.
                    if !headers
                        .iter()
                        .any(|(name, value)| self.is_secret(name, value))
                    {
                        let text = "This address is only for the agent that Bonekit has started.";
                        return Ok(Err((401, fail("wrong_secret", text))));
                    }
                    let path = request.path.unwrap_or_default();
                    if request.method != Some("POST") || !path.starts_with('/') {
                        return bad(405, "Only POST, for calls to a model.");
                    }
                    break (end, path.to_string(), headers);
                }
                Err(_) => return bad(400, "This is not a request."),
            }
        };
        let header = |name| {
            headers
                .iter()
                .find(|(n, _)| n == name)
                .and_then(|(_, v)| std::str::from_utf8(v).ok())
        };
        let length = header("content-length").and_then(|l| l.parse::<usize>().ok());
        let Some(length) = length.filter(|_| header("transfer-encoding").is_none()) else {
            return bad(411, "The request has to say its length.");
        };
        if length > BODY {
            let mut error = fail("request_too_large", "The request is too large.");
            error["max_bytes"] = BODY.into();
            return Ok(Err((413, error)));
        }
        if header("expect").is_some() {
            stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        }
        let mut body = bytes.split_off(end);
        body.truncate(length);
        let missing = length - body.len();
        if stream.take(missing as u64).read_to_end(&mut body)? < missing {
            return bad(400, "The request is not whole.");
        }
        Ok(Ok(Request {
            path,
            headers,
            body,
        }))
    }

    /// Each maker of models has its own place for the key.
    fn is_secret(&self, name: &str, value: &[u8]) -> bool {
        let shown = match name {
            "authorization" => value.strip_prefix(b"Bearer ").unwrap_or_default(),
            "x-api-key" | "x-goog-api-key" => value,
            _ => return false,
        };
        let secret = self.secret.as_bytes();
        // Looks at every letter, so that the time tells nothing.
        shown.len() == secret.len()
            && shown
                .iter()
                .zip(secret)
                .fold(0, |all, (a, b)| all | (a ^ b))
                == 0
    }
}

/// opencode sends the last text as a list, because only there it can be marked for the cache, and the same text as a plain
/// string from the next request on. In a paid run Claude read back nothing of the conversation, most likely because of that
/// change. So each text is a list, always. Nothing else changes, and `None` means that this is not such a request.
fn steady(body: &[u8]) -> Option<Vec<u8>> {
    type Object = BTreeMap<String, Box<RawValue>>;
    let mut request: Object = serde_json::from_slice(body).ok()?;
    let mut messages: Vec<Object> = serde_json::from_str(request.get("messages")?.get()).ok()?;
    for content in messages.iter_mut().filter_map(|m| m.get_mut("content")) {
        let text = content.get();
        // Claude's maker refuses a list with an empty text.
        if text.starts_with('"') && text != "\"\"" {
            *content =
                RawValue::from_string(format!(r#"[{{"type":"text","text":{text}}}]"#)).ok()?;
        }
    }
    request.insert(
        "messages".into(),
        serde_json::value::to_raw_value(&messages).ok()?,
    );
    serde_json::to_vec(&request).ok()
}

fn goes_up(name: &str) -> bool {
    matches!(name, "content-type" | "accept") || name.starts_with("anthropic-")
}

fn goes_down(name: &str) -> bool {
    matches!(name, "content-type" | "content-encoding" | "retry-after")
        || name.starts_with("bonekit-")
}

fn refuse(stream: &mut TcpStream, status: u16, error: Value) -> std::io::Result<()> {
    let (code, body) = (
        error["error"].as_str().unwrap_or_default(),
        error.to_string(),
    );
    let length = body.len();
    write!(
        stream,
        "HTTP/1.1 {status} \r\nContent-Type: application/json\r\nBonekit-Error: {code}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
    )
}

/// What the gateway has said about the cap of the run.
#[derive(Default)]
struct Cap {
    left: Option<u64>,
    closing: Option<bool>,
}

impl Cap {
    fn line(&mut self, line: &str) {
        match line.split_once(": ") {
            Some(("Bonekit-Credits-Left", n)) => self.left = n.parse().ok(),
            Some(("Bonekit-Closing", b)) => self.closing = b.parse().ok(),
            _ => {}
        }
    }
}

#[test]
fn a_text_that_was_sent_keeps_its_form() {
    let first = r#"{"model":"a","messages":[{"role":"system","content":[{"type":"text","text":"s"}]},{"role":"tool","tool_call_id":"1","content":[{"type":"text","text":"a\u00e9\n","cache_control":{"type":"ephemeral"}}]}],"tools":[{"z":1.50,"a":2}]}"#;
    let second = r#"{"model":"a","messages":[{"role":"system","content":[{"type":"text","text":"s"}]},{"role":"tool","tool_call_id":"1","content":"a\u00e9\n"},{"role":"assistant","content":null,"tool_calls":[{"id":"2"}]},{"role":"tool","tool_call_id":"2","content":""}],"tools":[{"z":1.50,"a":2}]}"#;
    let sent = |body: &str| String::from_utf8(steady(body.as_bytes()).unwrap()).unwrap();
    let mark = r#","cache_control":{"type":"ephemeral"}"#;
    let (before, _) = sent(first)
        .split_once("],\"model\"")
        .map(|(a, b)| (a.replace(mark, ""), b.to_string()))
        .unwrap();
    let after = sent(second);
    assert!(after.starts_with(&before), "{before}\n{after}");
    // Letters, numbers and the order of names stay as they were written.
    assert!(
        after.contains(r#""tools":[{"z":1.50,"a":2}]"#) && after.contains(r#""text":"a\u00e9\n""#)
    );
    assert!(after.contains(r#""content":null"#) && after.contains(r#""content":"""#));
    for other in ["", "[]", "{}", r#"{"messages":"a"}"#] {
        assert_eq!(steady(other.as_bytes()), None, "{other}");
    }
}
