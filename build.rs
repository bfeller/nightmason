use std::env;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_FEATURE_SDL").is_err() {
        return;
    }
    let target = env::var("TARGET").unwrap_or_default();
    if target.starts_with("x86_64") {
        // The dev symlink (libSDL2.so) is not installed; the runtime library is.
        let out = PathBuf::from(env::var("OUT_DIR").unwrap());
        let link = out.join("libSDL2.so");
        let _ = fs::remove_file(&link);
        symlink("/usr/lib/x86_64-linux-gnu/libSDL2-2.0.so.0", &link)
            .unwrap_or_else(|e| panic!("libSDL2: {e}"));
        println!("cargo:rustc-link-search=native={}", out.display());
    } else if target.starts_with("aarch64") {
        // Evaluated by the cross gcc inside the link container, not on the host.
        println!("cargo:rustc-link-search=native=/usr/lib/aarch64-linux-gnu");
        println!("cargo:rustc-link-search=native=/usr/aarch64-linux-gnu/lib");
    }
    println!("cargo:rustc-link-lib=dylib=SDL2");
}
