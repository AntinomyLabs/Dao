fn main() {
    // The speech crate links a Swift bridge on macOS; its runtime lives in /usr/lib/swift, and
    // Cargo applies a dependency's link arguments only to that dependency, so the app says it too.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    tauri_build::build()
}
