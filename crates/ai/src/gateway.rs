//! The calls of docs/ai-protocol.md.

use std::time::Duration;

use serde_json::{Value, json};
use ureq::config::AutoHeaderValue;
use ureq::http::{HeaderMap, Response, Uri};
use ureq::{Agent, Body, RequestBuilder};

/// An answer, or an object with `error` and `error_description`.
pub type Answer = Result<Value, Value>;

pub fn fail(error: &str, description: &str) -> Value {
    json!({ "error": error, "error_description": description })
}

pub fn unreachable() -> Value {
    fail(
        "unreachable",
        "The gateway does not answer. The editor and your own agent work as before.",
    )
}

pub enum Sent<'a> {
    Nothing,
    Json(Value),
    Form(&'a [(&'a str, &'a str)]),
}

pub struct Gateway {
    pub address: String,
    pub agent: Agent,
}

/// HTTPS, or an address on this computer, where nobody can listen in.
pub fn is_safe(address: &str) -> bool {
    let Ok(uri) = address.parse::<Uri>() else {
        return false;
    };
    let here = matches!(uri.host(), Some("127.0.0.1" | "[::1]" | "localhost"));
    // Before an @ there could be another name than the one that is asked.
    let plain = uri.authority().is_some_and(|a| !a.as_str().contains('@'));
    plain && (uri.scheme_str() == Some("https") || here && uri.scheme_str() == Some("http"))
}

impl Gateway {
    pub fn new(address: &str) -> Result<Gateway, Value> {
        if !is_safe(address) {
            let text = "The address of the gateway in the settings has to begin with https://.";
            return Err(fail("bad_settings", text));
        }
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            // The token would go along.
            .max_redirects(0)
            .max_redirects_will_error(false)
            // A connection that the other side has closed meanwhile would lose a call.
            .max_idle_connections(0)
            .timeout_connect(Some(Duration::from_secs(15)))
            // Nothing about this computer.
            .user_agent(AutoHeaderValue::None)
            .accept(AutoHeaderValue::None)
            .accept_encoding(AutoHeaderValue::None)
            .build()
            .into();
        let address = address.trim_end_matches('/').into();
        Ok(Gateway { address, agent })
    }

    pub fn get(&self, path: &str, token: &str, query: Option<(&str, &str)>) -> Answer {
        let mut request = self.agent.get(format!("{}{path}", self.address));
        if let Some((name, value)) = query {
            request = request.query(name, value);
        }
        let request = request.header("Authorization", format!("Bearer {token}"));
        answer(limit(request, 60).call())
    }

    pub fn post(&self, path: &str, token: Option<&str>, sent: Sent) -> Answer {
        let mut request = self.agent.post(format!("{}{path}", self.address));
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        // To finish a run takes as long as the maker of the model needs to end its last answer.
        let request = limit(request, 600);
        answer(match sent {
            Sent::Nothing => request.send_empty(),
            Sent::Form(fields) => request.send_form(fields.iter().copied()),
            Sent::Json(value) => request
                .header("Content-Type", "application/json")
                .send(value.to_string()),
        })
    }

    /// Asks again when the answer got lost. Only for calls that a `run_id` makes safe to repeat.
    pub fn post_again(&self, path: &str, token: &str, sent: &Value) -> Answer {
        let mut last = unreachable();
        for pause in [0, 1, 3] {
            std::thread::sleep(Duration::from_secs(pause));
            match self.post(path, Some(token), Sent::Json(sent.clone())) {
                Err(e) if e["error"] == "unreachable" => last = e,
                said => return said,
            }
        }
        Err(last)
    }

    /// Passes on what an agent asks of a model, as it is.
    pub fn model(
        &self,
        path: &str,
        run_token: &str,
        headers: &[(String, Vec<u8>)],
        body: &[u8],
    ) -> Result<Response<Body>, ureq::Error> {
        let mut request = self.agent.post(format!("{}/v1/model{path}", self.address));
        for (name, value) in headers {
            request = request.header(&name[..], &value[..]);
        }
        let token = format!("Bearer {run_token}");
        request.header("Authorization", token).send(body)
    }
}

pub fn limit<B>(request: RequestBuilder<B>, seconds: u64) -> RequestBuilder<B> {
    let request = request.config();
    let limit = Some(Duration::from_secs(seconds));
    request.timeout_global(limit).build()
}

/// How long the gateway asks to wait.
pub fn seconds(headers: &HeaderMap) -> Option<u64> {
    headers.get("retry-after")?.to_str().ok()?.parse().ok()
}

pub fn answer(response: Result<Response<Body>, ureq::Error>) -> Answer {
    let mut response = response.map_err(|_| unreachable())?;
    let ours = response.headers().contains_key("bonekit-error");
    let wait = seconds(response.headers());
    let text = response.body_mut().read_to_vec();
    let said: Option<Value> = text.ok().and_then(|t| serde_json::from_slice(&t).ok());
    match said {
        Some(said) if said.is_object() && response.status() == 200 => Ok(said),
        Some(mut said) if ours && said["error"].is_string() => {
            if let Some(wait) = wait {
                said["retry_after"] = wait.into();
            }
            Err(said)
        }
        _ => Err(unreachable()),
    }
}

#[test]
fn only_safe_addresses() {
    for good in [
        "https://gateway.example",
        "https://gateway.example/ai/",
        "http://127.0.0.1:8787",
        "http://localhost:1",
        "http://[::1]:1",
    ] {
        assert!(is_safe(good), "{good}");
    }
    for bad in [
        "",
        "gateway.example",
        "http://gateway.example",
        "http://127.0.0.1.example",
        "http://127.0.0.1@gateway.example",
        "https://gateway.example@other.example",
        "ftp://127.0.0.1",
        "file:///tmp",
    ] {
        assert!(!is_safe(bad), "{bad}");
    }
}
