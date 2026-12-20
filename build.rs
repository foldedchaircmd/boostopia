use std::{env, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=boostopia.rc");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=reisen-mascot.ico");
    // Resources (icon + manifest) only matter for the Windows executable; host unit tests skip them.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let out = env::var("OUT_DIR").unwrap();
    let obj = format!("{}/res.o", out);
    let st = Command::new("x86_64-w64-mingw32-windres").args(["boostopia.rc", "-O", "coff", "-o", &obj]).status().expect("windres missing");
    assert!(st.success());
    println!("cargo:rustc-link-arg-bins={}", obj);
}
