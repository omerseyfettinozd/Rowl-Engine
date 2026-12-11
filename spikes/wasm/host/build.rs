//! Embeds the guest wasm into the host binary.
//!
//! Preferred artifact: the canonical release build produced first by
//! scripts/pc.sh or scripts/android.sh. If that artifact is missing or
//! older than the guest source, build.rs compiles the guest itself into
//! target/wasm-guest with a separate CARGO_TARGET_DIR, avoiding a lock
//! fight with the outer host build.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().ok().and_then(|m| m.modified().ok())
}

fn is_fresh(candidate: &Path, source: &Path) -> bool {
    let Some(candidate_time) = modified(candidate) else {
        return false;
    };
    let Some(source_time) = modified(source) else {
        return true;
    };
    candidate_time >= source_time
}

fn copy_guest(src: &Path, dst: &Path) {
    fs::copy(src, dst).unwrap_or_else(|e| {
        panic!(
            "Konuk wasm kopyalanamadi ({} -> {}): {e}",
            src.display(),
            dst.display()
        )
    });
}

fn guest_artifact(base: &Path) -> PathBuf {
    base.join("wasm32-unknown-unknown")
        .join("release")
        .join("guest.wasm")
}

fn main() {
    let manifest_dir = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR bulunamadi"),
    );
    let workspace = manifest_dir
        .parent()
        .expect("host Cargo.toml bir ust dizinde olmali")
        .to_path_buf();

    let guest_src = workspace.join("guest").join("src").join("lib.rs");
    println!("cargo:rerun-if-changed={}", guest_src.display());
    println!(
        "cargo:rerun-if-changed={}",
        workspace.join("guest").join("Cargo.toml").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        workspace.join("Cargo.toml").display()
    );

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR bulunamadi"));
    let dest = out_dir.join("guest.wasm");

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(target_dir) = env::var_os("CARGO_TARGET_DIR") {
        candidates.push(guest_artifact(&PathBuf::from(target_dir)));
    }
    candidates.push(guest_artifact(&workspace.join("target")));
    candidates.push(guest_artifact(&workspace.join("target").join("wasm-guest")));

    if let Some(src) = candidates.iter().find(|p| is_fresh(p, &guest_src)) {
        copy_guest(src, &dest);
        return;
    }

    let nested_target = workspace.join("target").join("wasm-guest");
    fs::create_dir_all(&nested_target).unwrap_or_else(|e| {
        panic!(
            "Icli konuk hedef dizini olusturulamadi ({}): {e}",
            nested_target.display()
        )
    });

    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let status = Command::new(&cargo)
        .current_dir(&workspace)
        .env("CARGO_TARGET_DIR", &nested_target)
        .args([
            "build",
            "-p",
            "guest",
            "--target",
            "wasm32-unknown-unknown",
            "--release",
        ])
        .status()
        .unwrap_or_else(|e| panic!("Konuk wasm icin cargo calistirilamadi ({cargo}): {e}"));

    if !status.success() {
        panic!(
            "Konuk wasm derlenemedi. Once scripts/pc.sh betigini calistirin; \
             dogrudan host derlemesi bu noktada durur."
        );
    }

    let built = guest_artifact(&nested_target);
    if !built.exists() {
        panic!(
            "Konuk derlemesi basarili gorundu ama beklenen cikti yok: {}",
            built.display()
        );
    }
    copy_guest(&built, &dest);
}
