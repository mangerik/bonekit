//! The agent that works for Bonekit AI: opencode, a program of others under the MIT licence. It is fetched from the
//! release of its makers when it is first needed, only in the version that is pinned here, and never updates itself.
//!
//! It has nothing to do with an opencode that the person may use already: it gets a home of its own, and an environment
//! that holds none of the person's settings, sign-ins or keys.

use std::fs::{File, create_dir_all, remove_dir_all, rename, write};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use aws_lc_rs::digest::{Context, SHA256};
use serde_json::{Map, Value, json};

use crate::gateway::{fail, is_safe};
use crate::say;

const VERSION: &str = "2.6.6";
const FROM: &str = "https://github.com/anomalyco/opencode/releases/download/v2.6.6";
const LICENSE: &str = include_str!("../opencode/LICENSE");
const PROGRAM: &str = if cfg!(windows) {
    "opencode.exe"
} else {
    "opencode"
};

/// The file of the release for this computer, and its SHA-256 as GitHub gives it. For Intel and AMD the one that also
/// runs on older processors.
fn release() -> Option<(&'static str, &'static str)> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => (
            "opencode-darwin-arm64.zip",
            "bb743972e90a818371c432e7076646b7fb2872b94c8b3ebd31717de4c636253d",
        ),
        ("macos", "x86_64") => (
            "opencode-darwin-x64-baseline.zip",
            "49824b8285542ca3fa1650b0292ac67cc907b7b8371fa81c910281db9573043f",
        ),
        ("linux", "aarch64") => (
            "opencode-linux-arm64.tar.gz",
            "503b9673ef2d38ff0ac9253388b9eb51a239d7d11af2fc8388d9872e0a67bba2",
        ),
        ("linux", "x86_64") => (
            "opencode-linux-x64-baseline.tar.gz",
            "66c939505a2f03124afbe472501be419ab12c41458563ae09932c8bc6aa5072e",
        ),
        ("windows", "aarch64") => (
            "opencode-windows-arm64.zip",
            "e8bab42cbbb97230f08eb6cb62929037c15d41286f12b82a0b2efae314f61bbf",
        ),
        ("windows", "x86_64") => (
            "opencode-windows-x64-baseline.zip",
            "54bb4740b05b2be103e7dfaea15add8069a36eeffd4c3fbb940a69c2f1a0fa15",
        ),
        _ => return None,
    })
}

pub struct Agent {
    /// Where programs of this one are kept.
    folder: PathBuf,
}

impl Agent {
    pub fn new(folder: PathBuf) -> Agent {
        Agent { folder }
    }

    fn place(&self) -> PathBuf {
        self.folder.join(format!("opencode-{VERSION}"))
    }

    pub fn is_here(&self) -> bool {
        self.place().join(PROGRAM).is_file()
    }

    /// Fetches it if it is not here yet. `from` is another address with the same files, `read` as for `start`.
    pub fn fetch(&self, from: Option<&str>, read: &[&str]) -> Result<Value, Value> {
        if !self.is_here() {
            let (file, sum) = release().ok_or_else(|| {
                fail(
                    "no_agent",
                    "There is no agent of Bonekit AI for this computer.",
                )
            })?;
            let cannot = |_| {
                fail(
                    "cannot_keep",
                    "The agent cannot be written down on this computer.",
                )
            };
            create_dir_all(&self.folder).map_err(cannot)?;
            let lock = File::create(self.folder.join("fetching.lock")).map_err(cannot)?;
            if lock.try_lock().is_err() {
                let text = "Bonekit is already fetching the agent.";
                return Err(fail("already_fetching", text));
            }
            // What an earlier start that was broken off has left there.
            let new = self.folder.join("opencode.new");
            let _ = remove_dir_all(&new);
            create_dir_all(&new).map_err(cannot)?;
            let done = self.fill(&new, &format!("{}/{file}", from.unwrap_or(FROM)), sum);
            let done = done.and_then(|()| rename(&new, self.place()).map_err(cannot));
            if done.is_err() {
                let _ = remove_dir_all(&new);
            }
            done?;
        }
        let place = self.place();
        let read = self.start(reading(), 0, read).map_err(|_| no_place())?;
        // Every run begins with this. Where the sandbox does not hold, there is no agent and nothing to pay.
        #[cfg(target_os = "macos")]
        crate::fence::try_it(&place.join(PROGRAM), &self.home(), &read["environment"])
            .map_err(|why| fail("no_sandbox", &why))?;
        Ok(
            json!({ "name": "opencode", "version": VERSION, "program": place.join(PROGRAM), "license": place.join("LICENSE"), "read": read }),
        )
    }

    fn fill(&self, new: &Path, address: &str, sum: &str) -> Result<(), Value> {
        let archive = new.join("archive");
        if download(address, &archive)? != sum {
            let text =
                "The agent that was fetched is not the one that Bonekit knows. It was thrown away.";
            return Err(fail("wrong_agent", text));
        }
        let unpacked = unpack(&archive, new)
            && std::fs::remove_file(&archive).is_ok()
            && write(new.join("LICENSE"), LICENSE).is_ok();
        let text = "The agent cannot be unpacked on this computer.";
        unpacked
            .then_some(())
            .ok_or_else(|| fail("cannot_keep", text))
    }

    /// Where the agent keeps the conversations, and everything else of its own.
    fn home(&self) -> PathBuf {
        self.folder.join("home")
    }

    /// Everything that was said is to go, also if that is not possible yet.
    pub fn forget(&self) -> std::io::Result<()> {
        if !self.home().exists() {
            return Ok(());
        }
        write(self.folder.join("forget"), "")
    }

    /// Removes what is to go. While another program is at work on a run its agent still needs it, so a later start of
    /// this program does it. Says whether nothing is left to do.
    pub fn tidy(&self, busy: impl FnOnce() -> bool) -> bool {
        let wish = self.folder.join("forget");
        if !wish.exists() {
            return true;
        }
        if busy() {
            return false;
        }
        let gone = remove_dir_all(self.home()).is_ok() || !self.home().exists();
        gone && std::fs::remove_file(wish).is_ok()
    }

    /// How the agent is started with these settings, in the folder of the character and with the whole environment: it must
    /// get nothing else. On macOS this program starts it in a sandbox, where it speaks with this port only and reads of
    /// the person beside that folder only `read`. The other systems have no sandbox yet, and it can do there what its own
    /// rules allow.
    pub fn start(&self, settings: Value, port: u16, read: &[&str]) -> std::io::Result<Value> {
        let home = self.home();
        let temporary = home.join("tmp");
        create_dir_all(&temporary)?;
        // What was said is in there.
        #[cfg(unix)]
        std::fs::set_permissions(&home, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
        let mut environment = Map::new();
        for name in [
            "PATH",
            "LANG",
            "LC_ALL",
            "SystemRoot",
            "SystemDrive",
            "windir",
            "ComSpec",
            "PATHEXT",
        ] {
            if let Ok(value) = std::env::var(name) {
                environment.insert(name.into(), value.into());
            }
        }
        let home = home.to_string_lossy();
        let temporary = temporary.to_string_lossy();
        for (name, value) in [
            // Its settings, sign-ins and conversations, and the places of other agents where it looks for more.
            ("HOME", &home[..]),
            ("USERPROFILE", &home),
            ("TMPDIR", &temporary),
            ("TEMP", &temporary),
            ("TMP", &temporary),
            ("OPENCODE_CONFIG_CONTENT", &settings.to_string()),
            // The folder of a character may come from a stranger.
            ("OPENCODE_DISABLE_PROJECT_CONFIG", "1"),
            ("OPENCODE_DISABLE_CLAUDE_CODE", "1"),
            // It speaks with nobody but the local address.
            ("OPENCODE_DISABLE_MODELS_FETCH", "1"),
            ("OPENCODE_DISABLE_AUTOUPDATE", "1"),
        ] {
            environment.insert(name.into(), value.into());
        }
        let program = self.place().join(PROGRAM);
        if !cfg!(target_os = "macos") {
            return Ok(
                json!({ "program": program, "arguments": ["acp"], "environment": environment }),
            );
        }
        let mut words = vec![json!("fenced"), json!(port.to_string())];
        words.extend(read.iter().map(|path| json!(path)));
        words.extend([json!("--"), json!(program), json!("acp")]);
        let own = std::env::current_exe()?;
        Ok(json!({ "program": own, "arguments": words, "environment": environment }))
    }
}

pub fn no_place() -> Value {
    let text = "The agent has no place for its files on this computer.";
    fail("cannot_keep", text)
}

/// Only to repeat what was said. Without any model the agent opens no conversation, so it gets one that does not exist,
/// at an address where nobody can listen, and may do nothing.
fn reading() -> Value {
    let nobody = json!({ "id": "none", "name": "None" });
    let mut settings = settings(&nobody, "http://127.0.0.1:0", "");
    settings["permissions"] = json!([{ "action": "*", "resource": "*", "effect": "deny" }]);
    settings
}

/// Claude reads from its cache only what a request marks, and without it a run costs several times as much. No other
/// model gets the marks, and no other gets an effort. The gateway has to say who gets the words, and Claude's maker is one of them.
pub fn is_claude(model: &Value) -> bool {
    let to = model["data_goes_to"].as_array().into_iter().flatten();
    to.filter_map(Value::as_str)
        .any(|who| who.starts_with("Anthropic"))
}

/// For one run. The last rule that fits counts. What is denied altogether the model does not even see.
pub fn settings(model: &Value, address: &str, secret: &str) -> Value {
    let id = model["id"].as_str().unwrap_or_default();
    let rule = |action: &str, resource: &str, effect: &str| json!({ "action": action, "resource": resource, "effect": effect });
    let mut rules = vec![
        rule("*", "*", "deny"),
        // The tools of `bonekit mcp`, which the editor gives it for one folder.
        rule("bonekit_*", "*", "allow"),
        // The editor has made the folder already, and there is no second character in it.
        rule("bonekit_new", "*", "deny"),
    ];
    for file in ["drawing.svg", "character.toml"] {
        // The editor answers. It sees every change before it is made, and follows a link: opencode goes only by the name,
        // and would show the model any file that a `drawing.svg` from a stranger points to.
        rules.push(rule("read", file, "ask"));
        rules.push(rule("edit", file, "ask"));
    }
    // A title for the conversation would be one more call that the person pays for.
    let agents = ["plan", "general", "explore", "title"];
    let agents: Map<_, _> = agents
        .iter()
        .map(|a| (a.to_string(), json!({ "disabled": true })))
        .collect();
    let deny = |action: &str| rule(action, "*", "deny");
    let mut entry = json!({
        "name": model["name"],
        "capabilities": { "tools": true, "input": ["text", "image"], "output": ["text"] },
    });
    if is_claude(model) {
        entry["compatibility"] = json!({ "cacheFormat": "anthropic" });
        // It goes out as `reasoning_effort`. Left out, Claude takes its middle one, and once stopped at half a character.
        entry["settings"] = json!({ "reasoningEffort": "high" });
    }
    json!({
        "model": format!("bonekit/{id}"),
        "providers": { "bonekit": {
            "name": "Bonekit AI",
            "package": "@opencode/ai/providers/openai-compatible",
            "settings": { "baseURL": format!("{address}/v1"), "apiKey": secret },
            "models": { id: entry },
        } },
        "policies": [deny("provider.use"), rule("provider.use", "bonekit", "allow"), deny("websearch.use"), deny("skill.use")],
        "permissions": rules,
        "agents": agents,
        // Without its own tools for worktrees, whose removal it would offer beside `edit`, and without the three that ask
        // this computer for models of the person, at the ports 11434, 1234 and 8000.
        "plugins": ["-opencode.tools", "-opencode.provider.ollama", "-opencode.provider.lmstudio", "-opencode.provider.vllm"],
        "update": "disable",
        "share": "disabled",
        "automations": false,
        "snapshots": false,
        "formatter": false,
        "lsp": false,
        "warming": false,
    })
}

/// Gives the SHA-256 of what has come.
fn download(address: &str, to: &Path) -> Result<String, Value> {
    if !is_safe(address) {
        let text = "The address of the agent in the settings has to begin with https://.";
        return Err(fail("bad_settings", text));
    }
    let lost = || {
        fail(
            "agent_unreachable",
            "The agent could not be fetched. Try again later.",
        )
    };
    // GitHub sends on to the place where it keeps the files. Nothing of the person goes along, only the address.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(address.starts_with("https:"))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(3600)))
        .build()
        .into();
    let mut response = agent.get(address).call().map_err(|_| lost())?;
    let of = response.body().content_length();
    let mut from = response.body_mut().as_reader();
    let mut file = File::create(to).map_err(|_| lost())?;
    let (mut sum, mut piece) = (Context::new(&SHA256), vec![0; 64 * 1024]);
    let (mut bytes, mut told) = (0, 0);
    loop {
        let n = from.read(&mut piece).map_err(|_| lost())?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        // More than any of the files has. It would only fill the disk.
        if bytes > 200_000_000 {
            break;
        }
        sum.update(&piece[..n]);
        file.write_all(&piece[..n]).map_err(|_| lost())?;
        if bytes - told >= 4_000_000 {
            told = bytes;
            say("fetching", json!({ "bytes": bytes, "of": of }));
        }
    }
    let sum = sum.finish();
    Ok(sum.as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

/// Each of the three systems has a `tar` that reads its file of the release: on macOS and Windows it reads zip too.
// The rest of Bonekit starts no programs, see clippy.toml.
#[allow(clippy::disallowed_types)]
fn unpack(archive: &Path, to: &Path) -> bool {
    let tar = if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into());
        PathBuf::from(root).join("System32\\tar.exe")
    } else {
        "tar".into()
    };
    let mut command = std::process::Command::new(tar);
    command.arg("-xf").arg(archive).arg("-C").arg(to);
    command
        .arg(PROGRAM)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    // No console flashes up.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    command.status().is_ok_and(|s| s.success()) && to.join(PROGRAM).is_file()
}

#[test]
fn only_claude_is_asked_for_its_cache_and_an_effort() {
    for (to, claude) in [
        (json!(["LLM API Inc.", "Anthropic"]), true),
        (json!(["Anthropic PBC (country)"]), true),
        (json!(["LLM API Inc.", "Together AI"]), false),
        (json!([]), false),
        (Value::Null, false),
    ] {
        // The name is for the screen, and says nothing here.
        let model = json!({ "id": "a", "name": "Claude", "data_goes_to": to });
        let settings = settings(&model, "http://127.0.0.1:0", "");
        let entry = &settings["providers"]["bonekit"]["models"]["a"];
        let format = &entry["compatibility"]["cacheFormat"];
        assert_eq!(format == "anthropic", claude, "{to}");
        assert_eq!(entry.get("compatibility").is_some(), claude, "{to}");
        assert_eq!(
            entry["settings"]["reasoningEffort"] == "high",
            claude,
            "{to}"
        );
        assert_eq!(entry.get("settings").is_some(), claude, "{to}");
    }
}
