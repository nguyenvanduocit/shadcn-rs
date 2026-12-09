//! `edgescan [--allow FILE] [--list] [ROOT_FILE...]`
//!
//! With no root files it scans the crates GUI-MONO covers (gui, gui-tls, primitives, shadcn) of the repo it sits in,
//! against `tools/edgescan/allow.tsv`. `--list` prints every finding, allowed or not, for seeding the allowlist.
//! Exit 0 when every finding is allowed and no allowlist row is stale, 1 otherwise, 2 on a parse error.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use edgescan::{Stats, judge, parse_allow, scan_crate};

const CRATES: &[&str] = &["gui", "gui-tls", "primitives", "shadcn"];

fn main() -> ExitCode {
    let start = Instant::now();
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let repo = repo.canonicalize().unwrap_or(repo);
    let mut allow_file = repo.join("tools/edgescan/allow.tsv");
    let mut list = false;
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--allow" => match args.next() {
                Some(p) => allow_file = PathBuf::from(p),
                None => return usage(),
            },
            "--list" => list = true,
            s if s.starts_with("--") => return usage(),
            s => roots.push(PathBuf::from(s)),
        }
    }
    let base = if roots.is_empty() {
        roots = CRATES
            .iter()
            .map(|c| repo.join("crates").join(c).join("src/lib.rs"))
            .collect();
        repo.clone()
    } else {
        std::env::current_dir().unwrap_or_else(|_| repo.clone())
    };

    let mut stats = Stats::default();
    let mut findings = Vec::new();
    for root in &roots {
        match scan_crate(root, &base, &mut stats) {
            Ok(mut f) => findings.append(&mut f),
            Err(e) => {
                eprintln!("edgescan: {e}");
                return ExitCode::from(2);
            }
        }
    }
    for w in &stats.warnings {
        eprintln!("edgescan: warning: {w}");
    }
    if list {
        for f in &findings {
            println!("{f}");
        }
    }
    let allow = match read_allow(&allow_file) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("edgescan: {e}");
            return ExitCode::from(2);
        }
    };
    let verdict = judge(findings, &allow);
    for v in &verdict.violations {
        println!("VIOLATION {v}");
    }
    for (s, why) in &verdict.stale {
        println!("STALE allow.tsv:{} {}: {why}", s.line, s.path);
    }
    for (s, why) in &verdict.lower {
        println!("LOWER allow.tsv:{} {}: {why}", s.line, s.path);
    }
    let ok = verdict.violations.is_empty() && verdict.stale.is_empty();
    println!(
        "edgescan: {} files, {} fns, {} generic over a closure or element; {} kept, {} debt, {} violations, {} stale \
         ({} ms)",
        stats.files,
        stats.fns,
        stats.edge_fns,
        verdict.kept,
        verdict.debt,
        verdict.violations.len(),
        verdict.stale.len(),
        start.elapsed().as_millis()
    );
    if !ok {
        println!(
            "edgescan: make the fn a shell (box the closure or forward it to a non-generic or per-T helper; no closure \
             literal handed to another generic fn), or add a row with a reason to {}",
            allow_file.display()
        );
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn read_allow(path: &Path) -> Result<Vec<edgescan::Allow>, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => parse_allow(&t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn usage() -> ExitCode {
    eprintln!("usage: edgescan [--allow FILE] [--list] [ROOT_FILE...]");
    ExitCode::from(2)
}
