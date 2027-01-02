//! The only program of Bonekit that opens the network: it speaks docs/ai-protocol.md with a gateway, for the editor, and
//! looks for a newer version of the editor.
//!
//! It logs nothing. What it prints is for the program that has started it, and has no words of a request or an answer.

mod agent;
#[cfg(target_os = "macos")]
mod fence;
mod gallery;
mod gateway;
mod local;
#[cfg(test)]
#[path = "../../../tests/own.rs"]
mod own;
mod store;
mod update;

use std::io::Write;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use agent::{Agent, is_claude, no_place, settings};
use aws_lc_rs::digest::{SHA256, digest};
use gallery::Gallery;
use gateway::{Answer, Gateway, Sent, fail, is_safe};
use serde_json::{Value, json};
use store::Store;
use update::Updates;

const HELP: &str = "\
Connects an agent on this computer with a gateway for AI, see docs/ai-protocol.md, and looks for a newer version of the
editor. Made for other programs: it prints one JSON object on each line, with an `event`. A mistake is the event `error`
with a name, those of the gateway from the protocol, and the end is 1.

  bonekit-ai sign-in [--label <name>]      prints a code and the page where a person says yes to it, opens that page in
                                           the browser, and waits. <name> is how the list of devices calls this one.
                                           A line `waiting` has `max_devices` when the person has said yes and the
                                           account has no room for more than those, and null once that is over
  bonekit-ai sign-out                      ends the sign-in of this device
  bonekit-ai account                       credits, plan, and the models on offer that the agent can speak with.
                                           `remembered_as` is the word for this person beside what is remembered on
                                           this computer. It says nothing about them. Without an `account_id` from the
                                           gateway it is another one for each sign-in. `credits_page` is where
                                           credits are bought, or null if nobody has named a page
  bonekit-ai buy                           opens that page in the browser, and prints it. Nothing is bought by this
  bonekit-ai usage [--after <next>]        the runs of this account and what they cost, page by page
  bonekit-ai agent [--read <path>]...      fetches the agent, opencode, if it is not here yet, and prints where it is and
                                           where its licence is. While it comes there are lines `fetching`. `read` says
                                           how to start it without a run, only to repeat an earlier conversation
  bonekit-ai forget                        removes all conversations that the agent has kept, those of every account. Not
                                           during a run: then `later` is true, and a later start of this program does it
  bonekit-ai estimate <model> new|change [--drawing <bytes>] [--character <bytes>] [--pictures <number>]
                                           what a run may cost
  bonekit-ai run <model> new|change --cap <credits> [--read <path>]...
                                           begins a run and prints `ready` with an `address` and a `secret`: what the
                                           agent takes for the address of the model's maker, and for its key. `agent`
                                           says how to start the one that was fetched, with nothing else in its
                                           environment, or is null if there is none. Each call
                                           prints a line. The run ends with a line on the input, and prints its cost:
                                             {\"finish\": \"done\", \"check\": true}
                                           or \"stopped\" or \"failed\", and what bonekit check has said, or null. When the
                                           input ends without it, the run has failed
  bonekit-ai update look <editor>          whether there is a newer version than this one: `news` with its `version`, or
                                           `no_news`. <editor> is the program of the editor. `bytes` is null for a copy
                                           that does not come from a release of Bonekit, `here` says that it is fetched,
                                           and `trouble` why it cannot be installed where the editor lies
  bonekit-ai update known <editor>         the same from what was said last, without the network
  bonekit-ai update fetch <editor>         fetches it, with lines `fetching`, and goes on where an earlier one stopped
  bonekit-ai update install <editor> <file>
                                           gets it ready and prints `ready`. After the line {\"go\": true} and the end of
                                           the input it takes the place of the old one and is started. What came of it
                                           goes into <file>. Without that line nothing is changed. Has to be started from
                                           a copy of this program that lies somewhere else
  bonekit-ai --version

The agent is to be started in the folder of the character. On macOS it runs in a sandbox: it reads and writes that folder
and a home of its own, speaks with this program and with itself, and reaches nothing else, neither files nor the network.
Each <path> is a file or a folder that it may read beside that, and a file it may start too: the tools of Bonekit. The
folder of the character is one of them if it has another name through a link.
If the sandbox cannot be set up, `agent` ends with the error `no_sandbox`, and nothing starts the agent without it. On
Linux and Windows there is no sandbox yet, and <path> changes nothing.

`account`, `sign-out` and `run` first finish what an earlier run has left open. Each one that the gateway knows is a line
`settled`, with the same in it as `finished`.
With the errors `too_many_requests` and `service_limit_reached` comes `retry_after`, the seconds to wait. The first is
about this person, the second about everybody together.

The gateway is https://api.bonekit.com, or the one in settings.json, {\"gateway\": \"https://...\"}, in the folder bonekit-ai
where this system keeps settings. With BONEKIT_AI_SETTINGS that file is in the folder named there and has to name the
gateway, the token is kept in a file there too, and no browser is opened, for tests.
`credits_page` beside it names the page where credits are bought. Only for the gateway of Bonekit it is known without that.
`agent_from` names another https address for the files of the agent, whose checksums stay the same.";

/// shortcut: one of the three forms of the protocol, until the agent is set up for another one too.
const FORM: &str = "openai-chat";

/// How many characters of the name of a device the protocol allows.
const LABEL: usize = 100;

/// One line for the program that has started this one.
/// Gives whether anybody listens still. A run has to be finished all the same.
fn say(event: &str, mut what: Value) -> bool {
    what["event"] = event.into();
    writeln!(std::io::stdout(), "{what}").is_ok()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(|a| &a[..]).collect();
    // How the agent is started on macOS, see agent.rs. It has another home, where this program keeps nothing.
    #[cfg(target_os = "macos")]
    if let ["fenced", port, ref rest @ ..] = words[..]
        && let Ok(port) = port.parse()
        && let Some(end) = rest.iter().position(|w| *w == "--")
        && let [program, ref words @ ..] = rest[end + 1..]
    {
        eprintln!("{}", fence::enter(port, &rest[..end], program, words));
        return ExitCode::FAILURE;
    }
    // What was forgotten during a run.
    if let Some(store) = Store::new() {
        tidy(&store);
    }
    let done = match words[..] {
        ["--version"] => {
            println!("bonekit-ai {}{}", env!("CARGO_PKG_VERSION"), update::note());
            return ExitCode::SUCCESS;
        }
        ["sign-in"] => sign_in(None),
        ["sign-in", "--label", label] => sign_in(Some(label)),
        ["sign-out"] => sign_out(),
        ["account"] => account(),
        ["buy"] => buy(),
        ["update", "look", editor] => updates(editor).and_then(|u| u.look(false)),
        ["update", "known", editor] => updates(editor).and_then(|u| u.look(true)),
        ["update", "fetch", editor] => updates(editor).and_then(|u| u.fetch()),
        ["update", "install", editor, tell] => {
            updates(editor).and_then(|u| u.install(std::path::Path::new(tell)))
        }
        ["gallery", ref rest @ ..] => gallery(rest),
        ["agent", ref rest @ ..] => match readable(rest) {
            Some(read) => fetch(&read),
            None => return help(),
        },
        ["forget"] => forget(),
        ["usage"] => usage(None),
        ["usage", "--after", next] => usage(Some(next)),
        [
            "estimate",
            model,
            purpose @ ("new" | "change"),
            ref sizes @ ..,
        ] => match numbers(sizes) {
            Some(sizes) => estimate(model, purpose, sizes),
            None => return help(),
        },
        [
            "run",
            model,
            purpose @ ("new" | "change"),
            "--cap",
            cap,
            ref rest @ ..,
        ] => match cap.parse().ok().zip(readable(rest)) {
            Some((cap, read)) => run(model, purpose, cap, &read),
            None => return help(),
        },
        _ => return help(),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            say("error", error);
            ExitCode::FAILURE
        }
    }
}

/// Asks bonekit.com for pieces that people have shared, and sends one. Not among the words of `--help` before it is open.
fn gallery(words: &[&str]) -> Result<(), Value> {
    let g = Gallery::new()?;
    match words {
        ["list"] => g.list(false),
        ["list", "--known"] => g.list(true),
        ["files", "--known", name, ids @ ..] if !ids.is_empty() => g.files(name, ids, true),
        ["files", name, ids @ ..] if !ids.is_empty() => g.files(name, ids, false),
        ["send"] => g.send(None),
        ["send", file] => g.send(Some(std::path::Path::new(file))),
        ["again", own] => g.again(own),
        ["mine"] => g.states(false),
        ["mine", "--known"] => g.states(true),
        ["back", own] => g.back(own),
        ["link", own] => g.link(own),
        _ => Err(fail("bad_order", "This is no command of the gallery.")),
    }
}

fn help() -> ExitCode {
    eprintln!("{HELP}");
    ExitCode::from(2)
}

/// `--drawing`, `--character` and `--pictures`.
fn numbers(words: &[&str]) -> Option<[u64; 3]> {
    let mut found = [0; 3];
    for pair in words.chunks(2) {
        let [name, number] = pair else { return None };
        let which = ["--drawing", "--character", "--pictures"]
            .iter()
            .position(|n| n == name)?;
        found[which] = number.parse().ok()?;
    }
    Some(found)
}

/// `--read`, as often as it is given.
fn readable<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    let mut found = vec![];
    for pair in words.chunks(2) {
        let ["--read", path] = pair else { return None };
        found.push(*path);
    }
    Some(found)
}

fn open() -> Result<(Store, Gateway), Value> {
    let not_yet = || fail("not_available", "Bonekit AI is not available yet.");
    let store = Store::new().ok_or_else(not_yet)?;
    let gateway = Gateway::new(&store.gateway().ok_or_else(not_yet)?)?;
    Ok((store, gateway))
}

fn signed_in() -> Result<(Store, Gateway, String), Value> {
    let (store, gateway) = open()?;
    let token = store.token(&gateway.address);
    let token = token.ok_or_else(|| fail("signed_out", "Sign in to use Bonekit AI."))?;
    Ok((store, gateway, token))
}

fn sign_in(label: Option<&str>) -> Result<(), Value> {
    let (store, gateway) = open()?;
    let mut fields = vec![("client_id", "bonekit-ai")];
    let label: Option<String> = label.map(|l| l.trim().chars().take(LABEL).collect());
    let label = label.filter(|l| !l.is_empty());
    fields.extend(label.as_deref().map(|l| ("device_label", l)));
    let code = gateway.post("/v1/device/code", None, Sent::Form(&fields))?;
    let text = |name: &str| code[name].as_str();
    let (Some(device_code), Some(user_code), Some(page)) = (
        text("device_code"),
        text("user_code"),
        text("verification_uri"),
    ) else {
        return Err(gateway::unreachable());
    };
    let whole = text("verification_uri_complete").filter(|p| is_safe(p));
    if !is_safe(page) {
        return Err(fail(
            "bad_page",
            "The gateway names a page that is not safe to open.",
        ));
    }
    let seconds = code["expires_in"].as_u64().unwrap_or(600);
    say(
        "code",
        json!({ "user_code": user_code, "verification_uri": page, "verification_uri_complete": whole, "expires_in": seconds }),
    );
    if store.system {
        open_page(whole.unwrap_or(page));
    }
    let (began, mut interval) = (
        Instant::now(),
        code["interval"].as_u64().unwrap_or(5).max(1),
    );
    let fields = [
        ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ("device_code", device_code),
        ("client_id", "bonekit-ai"),
    ];
    let mut asked_to_wait = 0;
    let mut full = Value::Null;
    let said = loop {
        if began.elapsed().as_secs() >= seconds {
            return Err(fail("expired_token", "The code is too old."));
        }
        std::thread::sleep(Duration::from_secs(interval.max(asked_to_wait)));
        asked_to_wait = 0;
        match gateway.post("/v1/device/token", None, Sent::Form(&fields)) {
            Ok(said) => break said,
            Err(error) => match error["error"].as_str() {
                Some("slow_down") => interval += 5,
                Some("authorization_pending") => {
                    let now = &error["max_devices"];
                    if *now != full {
                        full = now.clone();
                        say("waiting", json!({ "max_devices": full }));
                    }
                }
                Some("unreachable") => {}
                Some("too_many_requests") => {
                    asked_to_wait = error["retry_after"].as_u64().unwrap_or(0);
                    if began.elapsed().as_secs() + asked_to_wait >= seconds {
                        return Err(error);
                    }
                }
                _ => return Err(error),
            },
        }
    };
    let token = said["access_token"]
        .as_str()
        .ok_or_else(gateway::unreachable)?;
    let revoke = |token: &str| gateway.post("/v1/device/revoke", Some(token), Sent::Nothing);
    let before = store.token(&gateway.address);
    let place = store.keep(&gateway.address, token).inspect_err(|_| {
        let _ = revoke(token);
    })?;
    // Nobody could use it any more.
    if let Some(before) = before {
        let _ = revoke(&before);
    }
    let note = "This system has no safe place for passwords that Bonekit can use. The sign-in is in a file that only you can read.";
    say(
        "signed_in",
        json!({ "kept_in": place, "note": (place == "file").then_some(note) }),
    );
    Ok(())
}

/// In the browser of the person. When that fails, the address that was printed is still there to be copied.
// The rest of Bonekit starts no programs, see clippy.toml.
#[allow(clippy::disallowed_types)]
fn open_page(address: &str) {
    let (program, before): (_, &[&str]) = if cfg!(windows) {
        // No shell reads the address.
        ("rundll32.exe", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("/usr/bin/open", &[])
    } else {
        ("xdg-open", &[])
    };
    let nothing = std::process::Stdio::null;
    let _ = std::process::Command::new(program)
        .args(before)
        .arg(address)
        .stdin(nothing())
        .stdout(nothing())
        .stderr(nothing())
        .spawn();
}

fn sign_out() -> Result<(), Value> {
    let (store, gateway, token) = match signed_in() {
        Err(error) if error["error"] == "signed_out" => {
            say("signed_out", json!({ "revoked": true }));
            return Ok(());
        }
        found => found?,
    };
    if settle(&store, &gateway, &token) {
        return Err(fail(
            "run_in_progress",
            "A run is still going on. Finish it first.",
        ));
    }
    let revoked = match gateway.post("/v1/device/revoke", Some(&token), Sent::Nothing) {
        Ok(_) => true,
        Err(error) => ["session_revoked", "session_expired", "invalid_token"]
            .iter()
            .any(|e| error["error"] == *e),
    };
    store.forget(&gateway.address);
    let note = "The gateway did not answer. Sign this device out on the page of your account too.";
    say(
        "signed_out",
        json!({ "revoked": revoked, "note": (!revoked).then_some(note) }),
    );
    Ok(())
}

fn account() -> Result<(), Value> {
    let (store, gateway, token) = signed_in()?;
    settle(&store, &gateway, &token);
    let mut account = gateway.get("/v1/account", &token, None)?;
    let id = account["account_id"].as_str().filter(|id| !id.is_empty());
    let whose = match id {
        Some(id) => format!("account {} {id}", gateway.address),
        None => format!("sign-in {token}"),
    };
    account["remembered_as"] = short(&whose).into();
    account["credits_page"] = store.credits_page(&gateway.address).into();
    if let Some(models) = account["models"].as_array_mut() {
        models.retain(|m| m["api"] == FORM);
    }
    say("account", account);
    Ok(())
}

/// Needs no sign-in: the page has one of its own.
fn buy() -> Result<(), Value> {
    let (store, gateway) = open()?;
    let nowhere = || fail("no_page", "Nobody has named a page to buy credits on.");
    let page = store.credits_page(&gateway.address).ok_or_else(nowhere)?;
    if store.system {
        open_page(&page);
    }
    say("buy", json!({ "credits_page": page }));
    Ok(())
}

/// For the copy of the editor whose program this is.
fn updates(editor: &str) -> Result<Updates, Value> {
    let store = Store::new().ok_or_else(no_place)?;
    Ok(Updates::new(store.updates, editor))
}

/// Tells one from another, and cannot be turned back into the token or the id.
fn short(whose: &str) -> String {
    let sum = digest(&SHA256, whose.as_bytes());
    sum.as_ref()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Needs neither a sign-in nor a gateway: the conversations are on this computer.
fn forget() -> Result<(), Value> {
    let store = Store::new().ok_or_else(no_place)?;
    Agent::new(store.programs.clone())
        .forget()
        .map_err(|_| no_place())?;
    say("forgotten", json!({ "later": !tidy(&store) }));
    Ok(())
}

/// Whether nothing is left that was to be forgotten.
fn tidy(store: &Store) -> bool {
    Agent::new(store.programs.clone()).tidy(|| store.left("").1)
}

/// Needs no sign-in: the agent is no secret, and nobody pays for it.
fn fetch(read: &[&str]) -> Result<(), Value> {
    let (store, _) = open()?;
    let settings = store.settings().unwrap_or_default();
    let from = settings["agent_from"].as_str();
    say("agent", Agent::new(store.programs).fetch(from, read)?);
    Ok(())
}

/// What the account says about a model, if the agent can speak with it.
fn model_for_agent(gateway: &Gateway, token: &str, id: &str) -> Answer {
    let account = gateway.get("/v1/account", token, None)?;
    let models = account["models"].as_array();
    let Some(model) = models.and_then(|all| all.iter().find(|m| m["id"] == id)) else {
        return Err(fail("model_not_offered", "This model is not on offer."));
    };
    if model["api"] != FORM {
        let text = "This version of Bonekit cannot work with this model.";
        return Err(fail("model_not_known", text));
    }
    Ok(model.clone())
}

fn usage(after: Option<&str>) -> Result<(), Value> {
    let (_, gateway, token) = signed_in()?;
    say(
        "usage",
        gateway.get("/v1/runs", &token, after.map(|next| ("after", next)))?,
    );
    Ok(())
}

fn estimate(
    model: &str,
    purpose: &str,
    [drawing, character, pictures]: [u64; 3],
) -> Result<(), Value> {
    let (_, gateway, token) = signed_in()?;
    let asked = json!({ "model": model, "purpose": purpose, "drawing_bytes": drawing, "character_bytes": character, "pictures": pictures });
    say(
        "estimate",
        gateway.post("/v1/estimate", Some(&token), Sent::Json(asked))?,
    );
    Ok(())
}

// The rest of Bonekit opens no network, see clippy.toml. This program is there to do it.
#[allow(clippy::disallowed_types)]
fn run(model: &str, purpose: &str, cap: u64, read: &[&str]) -> Result<(), Value> {
    let (store, gateway, token) = signed_in()?;
    settle(&store, &gateway, &token);
    let here = |_| {
        fail(
            "no_local_address",
            "This computer gives the agent no address.",
        )
    };
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(here)?;
    let place = listener.local_addr().map_err(here)?;
    let address = format!("http://{place}");
    let agent = Agent::new(store.programs.clone());
    let chosen = match agent.is_here() {
        true => Some(model_for_agent(&gateway, &token, model)?),
        false => None,
    };
    let secret = random::<32>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let steady = chosen.as_ref().is_some_and(is_claude);
    let start =
        chosen.map(|model| agent.start(settings(&model, &address, &secret), place.port(), read));
    let mut start = start.transpose().map_err(|_| no_place())?;
    if let Some(start) = start.as_mut().filter(|_| !steady) {
        // The editor hands it on to the tools of Bonekit, which ask less of a small model.
        start["environment"]["BONEKIT_SMALL_MODEL"] = "1".into();
    }
    let run_id = run_id();
    let cannot = |_| {
        fail(
            "cannot_keep",
            "The run cannot be written down on this computer.",
        )
    };
    let mut open = store.begin(&gateway.address, &run_id).map_err(cannot)?;
    let asked = json!({ "run_id": run_id, "model": model, "purpose": purpose, "cap_credits": cap });
    let begun = match gateway.post_again("/v1/runs", &token, &asked) {
        Ok(begun) => begun,
        Err(error) => {
            // It may have begun all the same: an earlier answer can be lost. So it stays written down until the gateway
            // has said that it is over, or that it knows no such run.
            if error["error"] != "unreachable" {
                let over = json!({ "result": "failed", "check": null });
                if is_known(&finish(&gateway, &token, &run_id, &over)) {
                    open.settled();
                }
            }
            return Err(error);
        }
    };
    let run_token = begun["run_token"].as_str().unwrap_or_default().into();
    let local = local::Local {
        gateway: Gateway::new(&gateway.address)?,
        run_token,
        secret: secret.clone(),
        steady,
    };
    local::serve(listener, local);
    say(
        "ready",
        json!({ "run_id": run_id, "address": address, "secret": secret, "cap_credits": begun["cap_credits"], "expires_at": begun["expires_at"], "agent": start }),
    );
    let over = order();
    open.ends(&over);
    let done = finish(&gateway, &token, &run_id, &over);
    if is_known(&done) {
        open.settled();
    }
    say("finished", done?);
    Ok(())
}

/// Waits for the line that ends a run.
fn order() -> Value {
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let said: Value = serde_json::from_str(&line).unwrap_or_default();
        let check = &said["check"];
        if let Some(result @ ("done" | "stopped" | "failed")) = said["finish"].as_str()
            && (check.is_null() || check.is_boolean())
        {
            return json!({ "result": result, "check": check });
        }
        say(
            "error",
            fail(
                "bad_order",
                "Only a line that finishes the run is known here.",
            ),
        );
    }
    json!({ "result": "failed", "check": null })
}

fn finish(gateway: &Gateway, token: &str, run_id: &str, over: &Value) -> Answer {
    gateway.post_again(&format!("/v1/runs/{run_id}/finish"), token, over)
}

/// Whether the gateway has said what became of a run.
fn is_known(done: &Answer) -> bool {
    done.as_ref()
        .map_or_else(|error| error["error"] == "unknown_run", |_| true)
}

/// Finishes the runs that are still open, because their credits are set aside, and says what they have cost. Gives whether
/// another program is at work on one.
fn settle(store: &Store, gateway: &Gateway, token: &str) -> bool {
    let (left, busy) = store.left(&gateway.address);
    for (run_id, over, open) in left {
        // Its program ended in the middle.
        let over = over.unwrap_or_else(|| json!({ "result": "failed", "check": null }));
        let done = finish(gateway, token, &run_id, &over);
        if is_known(&done) {
            open.settled();
        }
        if let Ok(done) = done {
            say("settled", done);
        }
    }
    busy
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("the system gives random numbers");
    bytes
}

/// A UUID, version 4.
fn run_id() -> String {
    let mut b = random::<16>();
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let hex: String = b.iter().map(|b| format!("{b:02x}")).collect();
    [
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..],
    ]
    .join("-")
}
