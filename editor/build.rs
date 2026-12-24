fn main() {
    // The icon of the program file. `cfg(windows)` would ask about the computer that builds, which can be another system.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("icon/icon.ico")
            .compile()
            .expect("the resource compiler comes with the linker that Rust needs for Windows");
    }
}
