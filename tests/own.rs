//! How the tests of every program here remove a folder: never by themselves, always with this. A path that is one step
//! too short is the temp folder of the person who runs them, with the files of all their programs in it.

use std::path::{Component, Path};

/// Removes a folder that this run of the tests has made: it lies in the temp folder, in or as one with `bonekit` and the
/// number of this process in its name, or it lies in what cargo gives the tests of this repository. Anything else ends
/// the test before a file is touched.
pub fn remove(folder: impl AsRef<Path>) -> std::io::Result<()> {
    let folder = folder.as_ref();
    let temp = std::env::temp_dir();
    // Some tests know it by its real name.
    let real = temp.canonicalize().unwrap_or_else(|_| temp.clone());
    let within = folder
        .strip_prefix(&temp)
        .or_else(|_| folder.strip_prefix(&real))
        .ok();
    let own = |name: &std::ffi::OsStr| {
        let name = name.to_string_lossy();
        let number = std::process::id().to_string();
        name.starts_with("bonekit")
            && name
                .split(|c: char| !c.is_ascii_digit())
                .any(|n| n == number)
    };
    // Only the first kind of test has a folder of cargo, and only the editor has settings.
    let cargo = option_env!("CARGO_TARGET_TMPDIR").map(Path::new);
    let settings = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/settings");
    let under = |place: &Path| folder.starts_with(place) && folder != place;
    let inside = |place: &Path| under(place) || place.canonicalize().is_ok_and(|p| under(&p));
    let first = within.and_then(|w| w.components().next());
    let ours = matches!(first, Some(Component::Normal(name)) if own(name))
        || cargo.is_some_and(inside)
        || inside(&settings);
    // The temp folder itself may be named in a roundabout way, what lies in it may not.
    let up = within
        .unwrap_or(folder)
        .components()
        .any(|p| p == Component::ParentDir);
    assert!(
        ours && !up,
        "a test may only remove what it made itself, not {}",
        folder.display()
    );
    std::fs::remove_dir_all(folder)
}

/// Ends a test whose settings would be those of a person: `cargo` leaves BONEKIT_EDITOR_SETTINGS as it is if somebody has
/// set it, and the tests write there and take away.
#[allow(dead_code)]
pub fn settings(folder: &Path) {
    let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/settings");
    let up = folder.components().any(|p| p == Component::ParentDir);
    assert!(
        folder.starts_with(ours) && !up,
        "take BONEKIT_EDITOR_SETTINGS away before you run the tests, or they work in {}",
        folder.display()
    );
}
