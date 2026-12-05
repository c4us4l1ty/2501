use std::env;
use std::process::Command;

fn main() {
    let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(rustc)
        .arg("--version")
        .output()
        .expect("Cargo's RUSTC must be executable to record build provenance");
    if !output.status.success() {
        panic!("Cargo's RUSTC --version command failed");
    }
    let version = String::from_utf8(output.stdout)
        .expect("rustc --version output must be UTF-8")
        .trim()
        .to_owned();
    println!("cargo:rustc-env=EIGENSTATE_RUSTC_VERSION={version}");
    println!(
        "cargo:rustc-env=EIGENSTATE_TARGET={}",
        env::var("TARGET").expect("Cargo must set TARGET for the build")
    );
}
