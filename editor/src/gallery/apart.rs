//! A stranger's piece is built in a second process of this same program, which ends itself when it takes too long or too
//! much memory. A drawing can be small, keep every other limit, and still have so many crossings that it would hold up
//! the whole computer.

#![expect(
    clippy::disallowed_types,
    reason = "this program starts itself, and nothing else"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio, exit};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

use bonekit_core::gate::{self, Piece};
use serde_json::{Value, json};

/// The word that makes this program build one piece and end. It is for the editor alone.
pub const ORDER: &str = "--build-a-piece";
/// Seconds and bytes, the same as on the server.
const MOST: [&str; 2] = ["20", "256000000"];
/// How it ends when it reaches one of them.
const TOO_MUCH: i32 = 3;

/// Why there is nothing to see.
pub enum No {
    TooMuch,
    NotTaken,
}

/// One after the other, so that many of them together take no more than one may.
static ONE: Mutex<()> = Mutex::new(());

/// The texts as the gate lets them through, and the built file. Nothing is begun for somebody who no longer `waits`.
pub fn build(
    program: &Path,
    drawing: &str,
    data: Option<&str>,
    waits: impl Fn() -> bool,
) -> Result<(Piece, Vec<u8>), No> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if !waits() {
        return Err(No::NotTaken);
    }
    let mut command = Command::new(program);
    command.arg(ORDER).args(MOST);
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    command.stderr(Stdio::null());
    let mut child = command.spawn().map_err(|_| No::NotTaken)?;
    let texts = json!({ "drawing": drawing, "data": data }).to_string();
    if let Some(mut to) = child.stdin.take() {
        // If it is gone already, its end says why.
        let _ = to.write_all(texts.as_bytes());
    }
    let (mut line, mut bytes) = (String::new(), vec![]);
    if let Some(from) = child.stdout.take() {
        let mut from = BufReader::new(from);
        let _ = from.read_line(&mut line);
        let _ = from.read_to_end(&mut bytes);
    }
    let end = child.wait().map_err(|_| No::NotTaken)?;
    if end.code() == Some(TOO_MUCH) {
        return Err(No::TooMuch);
    }
    let said: Value = serde_json::from_str(&line).map_err(|_| No::NotTaken)?;
    let text = |name: &str| said[name].as_str().map(String::from);
    let drawing = text("drawing").filter(|_| end.success());
    let piece = Piece {
        drawing: drawing.ok_or(No::NotTaken)?,
        data: text("data"),
    };
    Ok((piece, bytes))
}

/// What the second process does, with these limits of seconds and bytes.
pub fn child(seconds: &str, bytes: &str) -> ExitCode {
    let (Ok(seconds), Ok(bytes)) = (seconds.parse(), bytes.parse()) else {
        return ExitCode::from(2);
    };
    LEFT.store(bytes, Relaxed);
    COUNTS.store(true, Relaxed);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(seconds));
        exit(TOO_MUCH);
    });
    let built = || {
        let mut texts = vec![];
        std::io::stdin().read_to_end(&mut texts).ok()?;
        let texts: Value = serde_json::from_slice(&texts).ok()?;
        let piece = gate::clean(texts["drawing"].as_str()?, texts["data"].as_str()).ok()?;
        let built = piece.build("piece").ok()?;
        let line = json!({ "drawing": piece.drawing, "data": piece.data });
        let mut to = std::io::stdout().lock();
        to.write_all(format!("{line}\n").as_bytes()).ok()?;
        to.write_all(&built.bytes).ok()?;
        to.flush().ok()
    };
    match built() {
        Some(()) => ExitCode::SUCCESS,
        None => ExitCode::FAILURE,
    }
}

static COUNTS: AtomicBool = AtomicBool::new(false);
static LEFT: AtomicUsize = AtomicUsize::new(0);

/// The memory of the system. Only the second process counts what it takes, and ends when that is more than it may be.
pub struct Memory;

fn takes(bytes: usize) {
    if COUNTS.load(Relaxed)
        && LEFT
            .try_update(Relaxed, Relaxed, |left| left.checked_sub(bytes))
            .is_err()
        // The end itself takes a little, and is not stopped by this once more.
        && COUNTS.swap(false, Relaxed)
    {
        exit(TOO_MUCH);
    }
}

fn gives(bytes: usize) {
    if COUNTS.load(Relaxed) {
        LEFT.fetch_add(bytes, Relaxed);
    }
}

// SAFETY: everything is done by the allocator of the system, with what it was asked for.
unsafe impl GlobalAlloc for Memory {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        takes(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        takes(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        gives(layout.size());
        unsafe { System.dealloc(at, layout) }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        takes(size);
        gives(layout.size());
        unsafe { System.realloc(at, layout, size) }
    }
}
