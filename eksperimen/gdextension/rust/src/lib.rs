//! The smallest extension that proves something: one function in Rust, called from GDScript.

use godot::prelude::*;

struct Bukti;

#[gdextension]
unsafe impl ExtensionLibrary for Bukti {}

#[derive(GodotClass)]
#[class(no_init)]
struct RustProof;

#[godot_api]
impl RustProof {
    /// The target is part of the answer, so the caller can see that this very library ran.
    #[func]
    fn add(a: i64, b: i64) -> GString {
        let text = format!(
            "{} from Rust on {}-{}",
            a + b,
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        GString::from(text.as_str())
    }
}
