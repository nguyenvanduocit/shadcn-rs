//! Keep the D280 exceptions to the randomized collection ban visible.
//! Clippy checks resolved types. This inventory also sees the deliberately
//! rejected examples in the engine's documentation.

use std::path::Path;

const REVIEWED: &[&str] = &[
    "devtools.rs", // Non-Unix authentication token hashes two counters. No collection or replayed draws.
    "engine.rs",   // Negative examples for Parts.
    "hash.rs",     // The alias definitions supply Fixed explicitly.
    "random.rs",   // Entropy for the recorded seed.
];

#[expect(clippy::expect_used, reason = "an unreadable source tree is a failed audit")]
fn collect(root: &Path, dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("source directory") {
        let path = entry.expect("source entry").path();
        if path.is_dir() {
            collect(root, &path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let code = std::fs::read_to_string(&path).expect("source");
            let map = code.lines().any(|line| {
                line.contains("RandomState")
                    || (line.contains("std::collections") && (line.contains("HashMap") || line.contains("HashSet")))
            });
            if map {
                found.push(
                    path.strip_prefix(root)
                        .expect("source path")
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
}

#[test]
fn randomized_collections_are_in_the_order_audit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    collect(&root, &root, &mut found);
    found.sort_unstable();
    assert_eq!(
        found, REVIEWED,
        "review the randomized collections for observable traversal order"
    );
}
