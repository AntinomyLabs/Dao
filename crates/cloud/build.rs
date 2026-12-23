//! The speech crate links a Swift bridge on macOS, and its generic code can bring that along into
//! this crate's tests. Cargo applies a dependency's link arguments only to that dependency, so the
//! place of Swift's runtime is said here too, as in app/build.rs.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
