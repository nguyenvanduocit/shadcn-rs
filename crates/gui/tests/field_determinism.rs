//! Keep an inventory of direct uses of the standard library's randomized
//! collections. Additions require reviewing the traversal for observable
//! ordering; the recorded-log tests exercise the actual dispatch order.

use std::path::Path;

const REVIEWED: &[&str] = &[
    "access/bound.rs",
    "access/tests.rs",
    "cache.rs",
    "canvas/mod.rs",
    "canvas/planner.rs",
    "component.rs",
    "component/children.rs",
    "component/control.rs",
    "component/presence.rs",
    "compositor/replay.rs",
    "devtools.rs",
    "engine.rs",
    "engine/disposal_cost.rs",
    "engine/verify.rs",
    "focus.rs",
    "gpu/mod.rs",
    "gpu/path.rs",
    "gpu/slug.rs",
    "holder.rs",
    "inspect.rs",
    "interact.rs",
    "layout/engine/calc.rs",
    "layout/frame.rs",
    "layout/layers.rs",
    "layout/mod.rs",
    "layout/patch.rs",
    "layout/referee.rs",
    // Stable model IDs select independent range roots. Child order comes from the model.
    "layout/referee/tests.rs",
    "layout/state.rs",
    "layout/tests.rs",
    "list/virtual_list/windowed.rs",
    "list/virtual_list/windowed/tests.rs",
    "mailbox.rs",
    "motion.rs",
    "random.rs",
    "reactive/runtime.rs",
    "scene.rs",
    // A parent-key lookup returns children in the order they were pushed from the model.
    "testing.rs",
    "text/color_glyph.rs",
    "value/source.rs",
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
