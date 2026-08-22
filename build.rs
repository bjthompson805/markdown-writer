fn main() {
    // `winresource` is a plain (non-target-gated) build-dependency - see the
    // comment in Cargo.toml. `CARGO_CFG_TARGET_OS` reflects the *target*
    // being built, so this is also correct when cross-compiling a Windows
    // build from another host OS (e.g. `--target x86_64-pc-windows-gnu`).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/markdown-writer.ico");
        res.set("FileDescription", "Markdown Writer");
        res.set("ProductName", "Markdown Writer");
        if let Err(e) = res.compile() {
            eprintln!("warning: failed to embed Windows resources: {e}");
        }
    }
}
