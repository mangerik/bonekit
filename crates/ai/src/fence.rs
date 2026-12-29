//! The sandbox of macOS that the agent runs in. Whatever its own rules say, and whatever a stranger has written into a
//! character, the system lets it at its own home folder, at the folder of the character, and at nothing else of the person.
//!
//! The editor starts `bonekit-ai fenced`, which becomes the agent: the rule depends on what listens on this computer at
//! that moment. The system starts the agent only once the rule holds, so there is no way around it when something fails.

use std::ffi::OsString;
use std::io::{Error, Result};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};

use rustix::io::Errno;
use rustix::net::{AddressFamily, SocketType, bind, socket};
use serde_json::Value;

const SANDBOX: &str = "/usr/bin/sandbox-exec";

/// The ports that macOS gives to programs that ask for any.
const ANY: std::ops::RangeInclusive<u16> = 49152..=65535;

/// How many of them the agent may speak with. It starts a small server of its own on the next one that is free, and
/// takes no other. The system needs four seconds to take in a rule with all of them, and a third of one for these.
const NEXT: u16 = 4096;

/// What every program needs to start, and nothing that this computer or this person has added.
const RULE: &str = r#"(version 1)
(deny default)
(allow file-read* (literal "/") (subpath "/System/Library") (subpath "/System/Cryptexes")
	(subpath "/System/Volumes/Preboot/Cryptexes") (subpath "/usr/lib") (subpath "/usr/share")
	(subpath "/private/var/db/timezone") (literal "/dev/null") (literal "/dev/random") (literal "/dev/urandom"))
(allow file-read-metadata (literal "/etc") (literal "/private/etc/localtime") (literal "/private/var/db") (literal "/System")
	(literal "/System/Volumes") (literal "/System/Volumes/Preboot") (literal "/tmp") (literal "/usr") (literal "/var"))
(allow file-write-data (literal "/dev/null"))
(allow process-fork)
(allow signal (target same-sandbox))
; Without the list of what else runs here, and with what words it was started.
(allow sysctl-read)
(deny sysctl-read (sysctl-name-prefix "kern.proc") (sysctl-name-prefix "net."))
(allow network-bind network-inbound (local ip "localhost:*"))
"#;

/// Becomes the agent, in the sandbox, and works in the folder in which this was started. It speaks with `ours`, where
/// `bonekit-ai` listens for this run, or with nobody if that is 0. Comes back only if something fails.
pub fn enter(ours: u16, read: &[&str], program: &str, words: &[&str]) -> Error {
    let ready = || {
        let mut ports = free_ports()?;
        ports.extend((ours > 0).then_some(ours));
        let folder = std::env::current_dir()?;
        let home = std::env::var("HOME").map_err(Error::other)?;
        command(Path::new(program), Path::new(&home), &folder, read, &ports)
    };
    match ready() {
        Ok(mut command) => command.args(words).exec(),
        Err(why) => why,
    }
}

/// Tries whether the agent starts in its sandbox on this computer, before anybody pays for a run.
pub fn try_it(program: &Path, home: &Path, environment: &Value) -> std::result::Result<(), String> {
    let failed = |what: &Path, why: &str| format!("{} cannot be started: {why}", what.display());
    let told = command(program, home, home, &[], &[]).and_then(|mut command| {
        let all = environment.as_object().into_iter().flatten();
        let all = all.filter_map(|(name, value)| Some((name, value.as_str()?)));
        command.current_dir(home).env_clear().envs(all);
        command.arg("--version").output()
    });
    let told = told.map_err(|e| failed(Path::new(SANDBOX), &e.to_string()))?;
    if told.status.success() {
        return Ok(());
    }
    let words = String::from_utf8_lossy(&told.stderr);
    let last = words.lines().rfind(|l| !l.trim().is_empty());
    Err(failed(
        program,
        last.unwrap_or(&told.status.to_string()).trim(),
    ))
}

/// The start of the agent in the sandbox. It reads `read` and starts what is a file there, writes in its home and in the
/// folder, and speaks with these ports of this computer.
// The rest of Bonekit starts no programs, see clippy.toml.
#[allow(clippy::disallowed_types)]
fn command(
    program: &Path,
    home: &Path,
    folder: &Path,
    read: &[&str],
    ports: &[u16],
) -> Result<std::process::Command> {
    let mut rule = String::from(RULE);
    let mut names: Vec<PathBuf> = vec![];
    // A path is no part of the rule, so that no sign in it can be taken for one.
    let mut name = |path: PathBuf| {
        names.push(path);
        format!("(param \"P{}\")", names.len() - 1)
    };
    let mut above = vec![];
    let all = [program].into_iter().chain(read.iter().map(Path::new));
    let all = all.map(|path| (path, false));
    for (path, writes) in all.chain([(home, true), (folder, true)]) {
        // The system goes by the real place. What is not there cannot be read either.
        let Ok(real) = path.canonicalize() else {
            continue;
        };
        // On the way there everything may be asked for by its name, but not listed. A link on the way is one of them.
        for way in [path, &real] {
            above.extend(way.ancestors().map(Path::to_path_buf));
        }
        let is_file = real.is_file();
        let real = name(real);
        rule += &format!("(allow file-read* (subpath {real}))\n");
        if writes {
            rule += &format!("(allow file-write* (subpath {real}))\n");
        }
        if is_file {
            rule += &format!("(allow process-exec (literal {real}))\n");
        }
    }
    above.sort();
    above.dedup();
    for path in above {
        rule += &format!("(allow file-read-metadata (literal {}))\n", name(path));
    }
    // Each one is named, in few signs, because the system takes no longer line than one megabyte. A rule for all of them
    // with the taken ones refused after it lets every address of the internet through by its number.
    rule += "(define (to port) (allow network-outbound (remote ip (string-append \"localhost:\" port))))\n";
    for port in ports {
        rule += &format!("(to \"{port}\")\n");
    }
    let mut command = std::process::Command::new(SANDBOX);
    command.args(["-p", &rule]);
    for (i, path) in names.iter().enumerate() {
        let mut given = OsString::from(format!("P{i}="));
        given.push(path);
        command.arg("-D").arg(given);
    }
    command.arg(program);
    Ok(command)
}

/// The ports on which the agent's own server may come to listen, without those that another program has already.
// The rest of Bonekit opens no network, see clippy.toml.
#[allow(clippy::disallowed_types)]
fn free_ports() -> Result<Vec<u16>> {
    let any = || std::net::TcpListener::bind("127.0.0.1:0");
    let three = [any()?, any()?, any()?];
    let mut last = [0; 3];
    for (port, listener) in last.iter_mut().zip(&three) {
        *port = listener.local_addr()?.port();
    }
    drop(three);
    Ok(after(last).filter(|port| is_free(*port)).collect())
}

/// macOS gives one port after the other. Where it is set to give them in no order, it can be any of them.
fn after(last: [u16; 3]) -> impl Iterator<Item = u16> {
    let step = |a: u16, b: u16| b > a && b - a < 64;
    let in_order = step(last[0], last[1]) && step(last[1], last[2]) && ANY.contains(&last[2]);
    let (from, many) = match in_order {
        true => (usize::from(last[2] - ANY.start()), NEXT.into()),
        false => (0, ANY.len()),
    };
    ANY.cycle().skip(from).take(many)
}

/// Without a word to who listens there. One that listens on every address of this computer is found too.
/// shortcut: one that listens only on the address of this computer in its own network is not, because the agent's server
/// may be given the same port. The rule cannot tell that address from this one either.
fn is_free(port: u16) -> bool {
    let four = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let six = SocketAddr::from((Ipv6Addr::LOCALHOST, port));
    [(AddressFamily::INET, four), (AddressFamily::INET6, six)]
        .into_iter()
        .all(|(family, address)| {
            let tried = socket(family, SocketType::STREAM, None).and_then(|s| bind(&s, &address));
            // A computer without the newer kind of address has nobody there.
            !matches!(tried, Err(Errno::ADDRINUSE | Errno::ACCESS))
        })
}

#[test]
fn the_next_ports_are_open_and_all_of_them_where_there_is_no_order() {
    let some = |last| after(last).collect::<Vec<_>>();
    let next = some([52399, 52400, 52403]);
    assert_eq!((next.len(), next[0], next[4095]), (4096, 52403, 56498));
    // After the last one it begins again.
    let round = some([65530, 65531, 65532]);
    assert_eq!(round[..5], [65532, 65533, 65534, 65535, 49152]);
    for last in [
        [60000, 50000, 51000],
        [50000, 60000, 60001],
        [1024, 1025, 1026],
    ] {
        assert_eq!(some(last).len(), 16384, "{last:?}");
    }
}

/// Held by a test that opens a port, and by one that starts a program meanwhile: that one would have the port too.
#[cfg(test)]
pub static PORTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
#[allow(clippy::disallowed_types)]
fn a_port_that_somebody_has_is_not_free() {
    let _alone = PORTS.lock();
    for address in ["127.0.0.1:0", "[::1]:0", "0.0.0.0:0", "[::]:0"] {
        let listener = std::net::TcpListener::bind(address).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(!is_free(port), "{address}");
        drop(listener);
        assert!(is_free(port), "{address}");
    }
}
