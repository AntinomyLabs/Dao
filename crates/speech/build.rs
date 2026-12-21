//! On macOS: compiles the bridge to Apple's speech recognizer (apple/AppleSpeech.swift) into a
//! static library and links it with the Swift runtime that ships with the system.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Oldest macOS the app runs on; the recognizer itself needs 26 and is checked at run time.
const MACOS_MIN: &str = "13.0";

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let source = "apple/AppleSpeech.swift";
    println!("cargo:rerun-if-changed={source}");
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64".to_owned(),
        Ok(other) => other.to_owned(),
        Err(_) => "arm64".to_owned(),
    };
    let optimize = if env::var("PROFILE").as_deref() == Ok("release") { "-O" } else { "-Onone" };
    let status = Command::new("xcrun")
        .args(["swiftc", "-parse-as-library", "-emit-library", "-static", optimize, "-swift-version", "5"])
        .args(["-module-name", "DaoAppleSpeech", "-target", &format!("{arch}-apple-macos{MACOS_MIN}")])
        .arg("-o")
        .arg(out.join("libdao_apple_speech.a"))
        .arg(source)
        .status()
        .expect("xcrun swiftc: install Xcode or its command line tools");
    assert!(status.success(), "the Swift bridge did not compile");

    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=dao_apple_speech");
    // Swift's runtime: compatibility shims from the toolchain, the rest from the system
    if let Some(toolchain) = swift_toolchain_libs() {
        println!("cargo:rustc-link-search=native={}", toolchain.display());
    }
    println!("cargo:rustc-link-search=native=/usr/lib/swift");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    for framework in ["Speech", "AVFoundation", "CoreMedia", "Foundation"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    // The on-device engine's Metal code checks the system version at run time with a function
    // from clang's runtime, which rustc's link leaves out; with link-time optimization the copy
    // in Rust's std is dropped too, and a release build fails to link without this.
    if let Some(runtime) = clang_runtime_libs() {
        println!("cargo:rustc-link-search=native={}", runtime.display());
        println!("cargo:rustc-link-lib=static=clang_rt.osx");
    }
}

/// The folder of `libclang_rt.osx.a`, as the toolchain's clang reports it.
fn clang_runtime_libs() -> Option<PathBuf> {
    let found = Command::new("xcrun").args(["clang", "-print-runtime-dir"]).output().ok()?;
    let dir = PathBuf::from(String::from_utf8(found.stdout).ok()?.trim());
    Some(dir).filter(|dir| dir.join("libclang_rt.osx.a").is_file())
}

/// `<toolchain>/usr/lib/swift/macosx`, found from where `swiftc` lives.
fn swift_toolchain_libs() -> Option<PathBuf> {
    let found = Command::new("xcrun").args(["--find", "swiftc"]).output().ok()?;
    let swiftc = PathBuf::from(String::from_utf8(found.stdout).ok()?.trim());
    let usr = swiftc.parent()?.parent()?;
    Some(Path::new(usr).join("lib/swift/macosx")).filter(|dir| dir.is_dir())
}
