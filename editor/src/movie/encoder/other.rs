//! Linux brings no encoder that is always there. The one of FFmpeg is used when the person has installed it: every
//! distribution has it as a package. The pictures go in through a pipe and come back the same way, never as a file.
#![allow(
    clippy::disallowed_types,
    reason = "starts ffmpeg, which reads and writes nothing but these pipes"
)]

use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use super::super::mp4::{Coded, units};
use super::{APART, bits};

const NONE: &str = "This computer has no encoder for films yet. Install the package \"ffmpeg\" with the software manager of your Linux, then open this again.";

/// The best first. The second is what Fedora has.
const KNOWN: [&str; 2] = ["libx264", "libopenh264"];

/// Begins every picture, because FFmpeg is asked for it.
const BEGIN: u8 = 9;

pub struct Encoder {
    child: Child,
    input: Option<ChildStdin>,
    pictures: Receiver<Coded>,
    said: Option<JoinHandle<String>>,
}

fn ffmpeg() -> Command {
    let mut command = Command::new("ffmpeg");
    command.args(["-hide_banner", "-loglevel", "error"]);
    command
}

fn start(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => NONE.into(),
        _ => format!("ffmpeg cannot be started: {e}."),
    }
}

/// The name of an encoder that this FFmpeg was built with.
fn encoder() -> Result<&'static str, String> {
    let said = ffmpeg()
        .arg("-encoders")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| start(&e))?;
    let said = String::from_utf8_lossy(&said.stdout);
    let has = |name: &&str| {
        said.lines()
            .any(|l| l.split_whitespace().nth(1) == Some(*name))
    };
    KNOWN.into_iter().find(has).ok_or_else(|| {
        "The ffmpeg on this computer was built without H.264. Install the full package \"ffmpeg\", then open this again.".into()
    })
}

/// Cuts the stream into pictures as it comes.
fn cut(mut from: impl Read, to: &Sender<Coded>) {
    let (mut held, mut more) = (vec![], vec![0; 1 << 16]);
    let begin = [0, 0, 1, BEGIN];
    let mut looked = begin.len();
    while let Ok(long) = from.read(&mut more)
        && long > 0
    {
        held.extend(&more[..long]);
        // The first bytes begin the picture that is held, so the next one begins behind them.
        while let Some(at) = held[looked.min(held.len())..]
            .windows(begin.len())
            .position(|w| w == begin)
        {
            let next = held.split_off(looked + at);
            let whole = std::mem::replace(&mut held, next);
            looked = begin.len();
            if to.send(units(&whole)).is_err() {
                return;
            }
        }
        looked = looked.max((held.len() + 1).saturating_sub(begin.len()));
    }
    if !held.is_empty() {
        // Nobody may want it any more.
        let _ = to.send(units(&held));
    }
}

impl Encoder {
    pub fn new(size: [u32; 2], rate: u32) -> Result<Encoder, String> {
        let name = encoder()?;
        let bits = bits(size, rate);
        let quality = match name {
            // As good as is needed, and at a hard moment not more than the services take.
            "libx264" => [
                "-crf",
                "15",
                "-maxrate",
                &(bits / 5 * 7).to_string(),
                "-bufsize",
                &(bits * 2).to_string(),
            ]
            .map(String::from)
            .to_vec(),
            _ => ["-b:v".into(), bits.to_string()].to_vec(),
        };
        let colours = [
            ("-color_range", "tv"),
            ("-colorspace", "bt709"),
            ("-color_primaries", "bt709"),
            ("-color_trc", "bt709"),
        ];
        let colours = || colours.into_iter().flat_map(|(key, value)| [key, value]);
        let (rate, apart) = (rate.to_string(), (rate * APART).to_string());
        let size = format!("{}x{}", size[0], size[1]);
        let mut child = ffmpeg()
            .args(["-f", "rawvideo", "-pix_fmt", "nv12", "-s", &size])
            .args(["-r", &rate])
            .args(colours())
            .args(["-i", "pipe:0", "-an", "-c:v", name, "-profile:v", "high"])
            .args(["-pix_fmt", "yuv420p", "-bf", "0", "-g", &apart])
            .args(quality)
            .args(colours())
            .args(["-bsf:v", "h264_metadata=aud=insert"])
            .args(["-f", "h264", "pipe:1"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| start(&e))?;
        let (output, errors) = (child.stdout.take(), child.stderr.take());
        let (output, mut errors) = (output.expect("a pipe"), errors.expect("a pipe"));
        let (sender, pictures) = channel();
        std::thread::spawn(move || cut(output, &sender));
        let said = std::thread::spawn(move || {
            let mut said = vec![];
            let _ = errors.read_to_end(&mut said);
            String::from_utf8_lossy(&said).into_owned()
        });
        Ok(Encoder {
            input: child.stdin.take(),
            child,
            pictures,
            said: Some(said),
        })
    }

    /// Its last line says why it gave up.
    fn failed(&mut self) -> String {
        self.input = None;
        let _ = self.child.wait();
        let said = self.said.take().and_then(|s| s.join().ok());
        let said = said.unwrap_or_default();
        let last = said.lines().rfind(|l| !l.trim().is_empty());
        format!(
            "ffmpeg could not make the film: {}",
            last.unwrap_or("it stopped without a word.")
        )
    }

    pub fn put(&mut self, nv12: &[u8]) -> Result<Vec<Coded>, String> {
        // shortcut: a stop is heard between two pictures, so not while ffmpeg itself hangs. Kill it from the thread of
        // the window if that is ever seen.
        let input = self.input.as_mut().expect("it is there until the end");
        match input.write_all(nv12) {
            Ok(()) => Ok(self.pictures.try_iter().collect()),
            Err(_) => Err(self.failed()),
        }
    }

    pub fn finish(&mut self) -> Result<Vec<Coded>, String> {
        self.input = None;
        let last = self.pictures.iter().collect();
        match self.child.wait() {
            Ok(end) if end.success() => Ok(last),
            _ => Err(self.failed()),
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // After a stop it still waits for pictures.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
