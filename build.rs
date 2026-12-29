use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=src/menu.m");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "macos" {
        return;
    }
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("menu.o");
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        arch => panic!("Unsupported Mac architecture {arch}"),
    };
    let status = Command::new("xcrun")
        .args([
            "clang",
            "-arch",
            arch,
            "-fobjc-arc",
            "-mmacosx-version-min=15.0",
            "-c",
            "src/menu.m",
            "-o",
        ])
        .arg(&object)
        .status()
        .expect("Xcode Command Line Tools are required");
    assert!(status.success(), "Failed to compile macOS menu controls");
    println!("cargo:rustc-link-arg={}", object.display());
}
