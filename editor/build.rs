use std::path::Path;

fn main() {
    // The icon of the program file. `cfg(windows)` would ask about the computer that builds, which can be another system.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("icon/icon.ico")
            .compile()
            .expect("the resource compiler comes with the linker that Rust needs for Windows");
    }
    player();
}

/// The player for web pages, which the editor puts into a page: BONEKIT_PLAYER is the whole path of the folder that
/// tools/build-player.sh fills. Without it the editor is built all the same, and says that it has none.
fn player() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=icon/icon.ico");
    println!("cargo:rerun-if-env-changed=BONEKIT_PLAYER");
    println!("cargo:rustc-check-cfg=cfg(bonekit_player)");
    let Ok(folder) = std::env::var("BONEKIT_PLAYER") else {
        return;
    };
    let js = Path::new(&folder).join("bonekit.js");
    let wasm = Path::new(&folder).join("bonekit.wasm");
    for file in [&js, &wasm] {
        println!("cargo:rerun-if-changed={}", file.display());
    }
    // One of another version could not read what this editor writes.
    let text = std::fs::read_to_string(&js).unwrap_or_default();
    let version = format!("// Bonekit {}", env!("CARGO_PKG_VERSION"));
    let same = text.lines().next() == Some(&version) && wasm.is_file();
    assert!(
        same,
        "BONEKIT_PLAYER: no player of this version is in {folder}. Run tools/build-player.sh"
    );
    println!("cargo:rustc-cfg=bonekit_player");
}
