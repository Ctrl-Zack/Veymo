use std::{env, path::PathBuf, process::Command};

fn main() {
    slint_build::compile("ui/main.slint").expect("UI did not compile");
    println!("cargo:rerun-if-changed=logo.ico");
    println!("cargo:rerun-if-changed=app.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_program_icon();
    }
}

fn embed_program_icon() {
    let object = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is set by Cargo")).join("icon.o");
    let built = Command::new("windres")
        .args(["app.rc", "-O", "coff", "-o"])
        .arg(&object)
        .status()
        .is_ok_and(|status| status.success());
    if built {
        println!("cargo:rustc-link-arg-bins={}", object.display());
    } else {
        println!("cargo:warning=windres is missing or failed, so the program file has no icon");
    }
}
