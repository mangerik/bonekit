fn main() {
    // The icon of the program file.
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("icon/icon.ico")
        .compile()
        .expect("the resource compiler comes with the linker that Rust needs on Windows");
}
