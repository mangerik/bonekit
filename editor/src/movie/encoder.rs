//! Who makes the H.264: what the system brings. Bonekit has no encoder of its own.

#[cfg(target_os = "macos")]
#[path = "encoder/mac.rs"]
mod system;
#[cfg(not(any(target_os = "macos", windows)))]
#[path = "encoder/other.rs"]
mod system;
#[cfg(windows)]
#[path = "encoder/windows.rs"]
mod system;

pub use system::Encoder;

/// Bits for a second, 10 or 17 million at 1920 x 1080. Drawings are flat and need less than what a camera sees: an edge
/// stays clean, and it is less than the 25 million that Instagram takes.
fn bits([w, h]: [u32; 2], rate: u32) -> u32 {
    w * h * if rate > 30 { 8 } else { 5 }
}

/// A picture that stands by itself comes every so many seconds, so that a player can jump to it.
const APART: u32 = 2;
