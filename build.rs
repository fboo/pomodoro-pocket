//! With `gizlet-os`, raylib-sys links a raylib built elsewhere: Gizlet
//! runtime 1's libraylib.so, in the directory GIZLET_RAYLIB_LIB names.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=GIZLET_RAYLIB_LIB");
    check_versions();
    if std::env::var_os("CARGO_FEATURE_GIZLET_OS").is_none() {
        return;
    }
    if let Some(dir) = std::env::var_os("GIZLET_RAYLIB_LIB") {
        println!("cargo:rustc-link-search=native={}", dir.to_string_lossy());
    }
}

/// The screen prints `CARGO_PKG_VERSION` and the Store reads `gizlet.toml`, so
/// a build where the two disagree would show one number and ship as another.
/// It stops here instead; `scripts/bump.py X.Y.Z` moves both at once.
fn check_versions() {
    println!("cargo:rerun-if-changed=gizlet.toml");
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into()));
    let Ok(text) = std::fs::read_to_string(root.join("gizlet.toml")) else {
        return;
    };
    let declared = text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "version").then(|| value.trim().trim_matches('"').to_string())
    });
    let Some(declared) = declared else {
        return;
    };
    let built = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    // CI writes its own suffix into the runner's gizlet.toml, never into the
    // repository's, so only the number before `-dev.N` or `+` has to agree.
    let base = declared.split(['-', '+']).next().unwrap_or("");
    assert!(
        base == built,
        "gizlet.toml says version {declared}, Cargo.toml says {built}: run scripts/bump.py {built}"
    );
}
