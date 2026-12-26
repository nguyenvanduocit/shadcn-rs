//! Identify the checkout that supplied gui, including Cargo git dependencies.
use std::path::Path;
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?;
    Some(value.trim().to_owned())
}

fn main() {
    println!("cargo::rerun-if-env-changed=GUI_COMMIT");
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var_os("GUI_COMMIT").is_some() {
        return;
    }
    // A new commit would otherwise recompile gui and everything above it in
    // each debug build (D544). Profiles that inherit release report "release".
    if std::env::var_os("PROFILE").is_none_or(|profile| profile != "release") {
        return;
    }
    // An unpacked dependency can sit inside an unrelated application checkout.
    if git(&["ls-files", "--error-unmatch", "src/lib.rs"]).is_none() {
        return;
    }
    let Some(commit) = git(&["rev-parse", "--verify", "HEAD"]) else {
        return;
    };
    // A detached checkout moves HEAD itself. A branch advances its ref.
    let reference = git(&["symbolic-ref", "-q", "HEAD"]);
    for name in ["HEAD", "packed-refs"].into_iter().chain(reference.as_deref()) {
        let Some(path) = git(&["rev-parse", "--git-path", name]) else {
            continue;
        };
        let path = Path::new(&path);
        if path.exists() {
            println!("cargo::rerun-if-changed={}", path.display());
        } else if name.starts_with("refs/") {
            // The first commit on a packed branch creates a loose ref
            // without changing HEAD or packed-refs.
            if let Some(parent) = path.ancestors().find(|p| p.is_dir()) {
                println!("cargo::rerun-if-changed={}", parent.display());
            }
        }
    }
    println!("cargo::rustc-env=GUI_COMMIT={commit}");
}
