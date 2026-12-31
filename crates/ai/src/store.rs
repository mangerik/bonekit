//! What is kept between two starts: the token of this device, and the runs that are not finished.

use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::gateway::{fail, is_safe};

const SERVICE: &str = "Bonekit AI";

/// The gateway of every copy that is told no other one.
const GATEWAY: &str = "https://api.bonekit.com";
/// Where the credits of that gateway are bought: the page of the account.
const CREDITS_PAGE: &str = "https://account.bonekit.com";

/// Where the pieces are that people have shared.
const GALLERY: &str = "https://bonekit.com";

pub struct Store {
    folder: PathBuf,
    /// For the agent, which is large and belongs to this computer alone.
    pub programs: PathBuf,
    /// For a newer version of the editor, until it is installed.
    pub updates: PathBuf,
    /// For the pieces of the gallery that were looked at. They can be fetched again.
    pub pieces: PathBuf,
    /// Off for tests, which must never touch the passwords or the browser of the person who runs them.
    pub system: bool,
}

impl Store {
    /// With `BONEKIT_AI_SETTINGS` everything is in that folder, the token too.
    pub fn new() -> Option<Store> {
        let var = |name| std::env::var_os(name).map(PathBuf::from);
        if let Some(folder) = var("BONEKIT_AI_SETTINGS") {
            return Some(Store {
                programs: folder.join("agent"),
                updates: folder.join("update"),
                pieces: folder.join("gallery"),
                folder,
                system: false,
            });
        }
        let folder = if cfg!(windows) {
            var("APPDATA")
        } else if cfg!(target_os = "macos") {
            var("HOME").map(|h| h.join("Library/Application Support"))
        } else {
            var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
        };
        let programs = if cfg!(windows) {
            var("LOCALAPPDATA")
        } else if cfg!(target_os = "macos") {
            folder.clone()
        } else {
            var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
        };
        let folder = folder?.join("bonekit-ai");
        let programs = programs?.join("bonekit-ai");
        Some(Store {
            programs: programs.join("agent"),
            updates: programs.join("update"),
            pieces: programs.join("gallery"),
            folder,
            system: true,
        })
    }

    /// `settings.json`, for example `{"gateway": "https://gateway.example"}`.
    pub fn settings(&self) -> Option<Value> {
        let text = std::fs::read(self.folder.join("settings.json")).ok()?;
        serde_json::from_slice(&text).ok()
    }

    /// The address in the settings, or the one of Bonekit. A folder of its own, as tests have, has none by itself.
    pub fn gateway(&self) -> Option<String> {
        let told = self.settings().unwrap_or_default();
        let own = self.system.then_some(GATEWAY);
        told["gateway"].as_str().or(own).map(Into::into)
    }

    /// Where the gallery is, in the same way.
    pub fn gallery(&self) -> Option<String> {
        let told = self.settings().unwrap_or_default();
        let own = self.system.then_some(GALLERY);
        told["gallery"].as_str().or(own).map(Into::into)
    }

    /// The page in the settings, or the one of Bonekit for its own gateway. The protocol does not carry it, and another
    /// gateway never leads to a page of Bonekit.
    pub fn credits_page(&self, gateway: &str) -> Option<String> {
        let told = self.settings().unwrap_or_default();
        let own = (gateway == GATEWAY).then_some(CREDITS_PAGE);
        let page = told["credits_page"].as_str().or(own);
        page.filter(|p| is_safe(p)).map(Into::into)
    }

    fn token_file(&self) -> PathBuf {
        self.folder.join("token.json")
    }

    /// The token belongs to the address, so another gateway in the settings never gets it.
    pub fn token(&self, gateway: &str) -> Option<String> {
        let entry = self
            .system
            .then(|| keyring::v1::Entry::new(SERVICE, gateway));
        if let Some(token) = entry.and_then(|e| e.ok()?.get_password().ok()) {
            return Some(token);
        }
        let kept: Value = serde_json::from_slice(&std::fs::read(self.token_file()).ok()?).ok()?;
        let token = kept["token"].as_str()?;
        (kept["gateway"] == gateway).then(|| token.into())
    }

    /// Says where it is now: `system`, or `file` when the system has no place for it.
    pub fn keep(&self, gateway: &str, token: &str) -> Result<&'static str, Value> {
        let entry = self
            .system
            .then(|| keyring::v1::Entry::new(SERVICE, gateway));
        if let Some(Ok(entry)) = entry
            && entry.set_password(token).is_ok()
        {
            let _ = std::fs::remove_file(self.token_file());
            return Ok("system");
        }
        let kept = json!({ "gateway": gateway, "token": token }).to_string();
        let write = self
            .make("")
            .and_then(|()| self.keep_private("token.json", &kept));
        let text = "The sign-in cannot be kept on this computer.";
        write.map_err(|_| fail("cannot_keep", text))?;
        Ok("file")
    }

    /// Writes a file that only this person can read, whole or not at all.
    pub fn keep_private(&self, name: &str, text: &str) -> std::io::Result<()> {
        let file = self.folder.join(name);
        let new = file.with_extension("new");
        let _ = std::fs::remove_file(&new);
        private()
            .create_new(true)
            .open(&new)?
            .write_all(text.as_bytes())?;
        std::fs::rename(&new, file)
    }

    pub fn folder(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    pub fn forget(&self, gateway: &str) {
        if self.system
            && let Ok(entry) = keyring::v1::Entry::new(SERVICE, gateway)
        {
            let _ = entry.delete_credential();
        }
        let _ = std::fs::remove_file(self.token_file());
    }

    pub fn make(&self, folder: &str) -> std::io::Result<()> {
        let mut builder = DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.recursive(true).create(self.folder.join(folder))
    }

    /// Writes a run down before the gateway hears of it. The lock says that this program is still at work on it.
    pub fn begin(&self, gateway: &str, run_id: &str) -> std::io::Result<Open> {
        self.make("runs")?;
        let path = self.folder.join("runs").join(run_id);
        let mut file = private().create_new(true).open(&path)?;
        file.lock()?;
        file.write_all(gateway.as_bytes())?;
        Ok(Open { path, file })
    }

    /// The runs that are not finished, each with what [`Open::ends`] has written down, and whether another program is at
    /// work on one.
    pub fn left(&self, gateway: &str) -> (Vec<(String, Option<Value>, Open)>, bool) {
        let (mut left, mut busy) = (Vec::new(), false);
        for entry in std::fs::read_dir(self.folder.join("runs"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            let Ok(mut file) = private().open(&path) else {
                continue;
            };
            if file.try_lock().is_err() {
                busy = true;
                continue;
            }
            let mut kept = String::new();
            let read = file.read_to_string(&mut kept).is_ok();
            let (of, over) = kept.split_once('\n').unwrap_or((&kept, ""));
            if read && of == gateway {
                let run_id = entry.file_name().to_string_lossy().into_owned();
                let over = serde_json::from_str(over).ok();
                left.push((run_id, over, Open { path, file }));
            }
        }
        (left, busy)
    }
}

/// A run that is written down.
pub struct Open {
    path: PathBuf,
    /// Its lock is held as long as this is.
    file: File,
}

impl Open {
    /// Writes down how the run ended, before the gateway hears of it. Without that it counts as one that broke off.
    pub fn ends(&mut self, over: &Value) {
        let _ = self.file.write_all(format!("\n{over}").as_bytes());
    }

    pub fn settled(self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// On Windows the folder already belongs to its user alone.
pub fn private() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

#[test]
fn a_copy_that_is_told_nothing_knows_the_gateway_of_bonekit() {
    let folder = std::env::temp_dir().join(format!("bonekit-ai-gateway-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let store = |system| Store {
        folder: folder.clone(),
        programs: folder.clone(),
        updates: folder.clone(),
        pieces: folder.clone(),
        system,
    };
    let ours = Some("https://api.bonekit.com".into());
    assert_eq!(
        (store(true).gateway(), store(false).gateway()),
        (ours.clone(), None)
    );
    let write = |text: &str| std::fs::write(folder.join("settings.json"), text).unwrap();
    write(r#"{"agent_from": "https://files.example"}"#);
    assert_eq!(
        (store(true).gateway(), store(false).gateway()),
        (ours, None)
    );
    write(r#"{"gateway": "https://gateway.example"}"#);
    let other = Some("https://gateway.example".into());
    assert_eq!(
        (store(true).gateway(), store(false).gateway()),
        (other.clone(), other)
    );
    // Only the gateway of Bonekit leads to its page, and no address that is not safe is opened.
    let page = |gateway| store(true).credits_page(gateway);
    let ours = "https://account.bonekit.com".to_string();
    assert_eq!(page("https://api.bonekit.com"), Some(ours));
    assert_eq!(page("https://gateway.example"), None);
    write(r#"{"credits_page": "https://pages.example/credits"}"#);
    let told = Some("https://pages.example/credits".to_string());
    assert_eq!(page("https://gateway.example"), told);
    write(r#"{"credits_page": "file:///Applications"}"#);
    assert_eq!(page("https://gateway.example"), None);
    crate::own::remove(folder).unwrap();
}

/// Only by hand, because it touches the passwords of the person who runs it. Three starts, with `keep`, `read` and
/// `remove`: `BONEKIT_AI_REAL_STORE=keep cargo test -- --ignored --exact store::by_hand_the_real_store --nocapture`
#[test]
#[ignore = "touches the real Keychain"]
fn by_hand_the_real_store() {
    let folder = std::env::temp_dir().join("bonekit-ai-by-hand");
    let store = Store {
        programs: folder.clone(),
        updates: folder.clone(),
        pieces: folder.clone(),
        folder,
        system: true,
    };
    let name = "TEST of bonekit-ai, may be deleted";
    match std::env::var("BONEKIT_AI_REAL_STORE").as_deref() {
        Ok("keep") => println!("kept in: {}", store.keep(name, "not a real token").unwrap()),
        Ok("read") => println!("read: {:?}", store.token(name)),
        Ok("remove") => {
            store.forget(name);
            println!("after removing: {:?}", store.token(name));
        }
        _ => println!("nothing done"),
    }
}
