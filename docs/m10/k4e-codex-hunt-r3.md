# K4e r3 — fresh Codex hunt (82f8e3f5-1207-4cf7-a1e2-4907d8655018) — FAIL

1. Systemic, class 7/8: a child removed from an unplaced layer keeps its old id. Show a keyed child in a deferred layer; hide the layer's declarer and remove the child; redeclare it while hidden; reveal → the replacement gets the original id n2.1.
   Root: reconciling a layer's descendants depends on queuing the layer for placement. hold_layers retains the matching layer root and returns; the hidden declarer skips declare, so the layer never sees the removal; on reveal renew patches the retained subtree where the old keyed child still matches. Path: patch.rs:394, patch.rs:1093, write.rs:262, patch.rs:1104.
2. Systemic, class 8: changing the window root's key keeps the whole subtree's ids ([n0.1, n1.1] → same). Disagrees with the referee, which includes the root key in its chain (referee.rs:279, 76).
   Root: the window passes its fixed root path into renew; reuse compares only element kind and component instance, so a key change skips release. Path: mod.rs:906, write.rs:126, patch.rs:115, identity.rs:46.

Nit: claim 6 overstates referee coverage — observe reads declarations every pass, judge_identity checks frame ids only after lay_out_once returns (write.rs:43, app.rs:901).
Stress/alloc attribution still open: dashboard script clicks root after opening Edit and the hit at its centre is the dialog label (scenes.rs:295); bigtable/feed cold panics are at scope checks (docs/m10/k4e-r3-stress-cold.log); +7 allocs also on pages without hidden content.
Probed classes 7, 8 directly; suites exercised 1, 10, 11, 12, 13, 16. 267 selected lib tests pass plain and cold; interaction 40 pass.

```rust
use gui::layout::{LayoutTree, UiState};
use gui::motion::Motion;
use gui::prelude::*;
use gui::text::TextSystem;
use gui::{Positioning, deferred, div};

#[test]
fn changed_window_root_key() {
    let mut tree = LayoutTree::new();
    let mut motion = Motion::default();
    let mut text = TextSystem::new();
    let mut pass = |key: u64| {
        let root = div().key(key).child(div().named("item")).into_element();
        tree.layout(&root, 100., 100., &UiState::default(), &mut motion, &mut text);
        tree.frame().nodes.iter().map(|n| n.id).collect::<Vec<_>>()
    };
    let before = pass(1);
    let after = pass(2);
    assert!(after.iter().all(|id| !before.contains(id)), "{before:?} -> {after:?}");
}

#[test]
fn replaced_child_of_unplaced_layer() {
    let mut tree = LayoutTree::new();
    let mut motion = Motion::default();
    let mut text = TextSystem::new();
    let mut pass = |hidden, present| {
        let mut layer = div();
        if present {
            layer = layer.child(div().key(42).named("item"));
        }
        let root = div()
            .display(if hidden { Display::None } else { Display::Flex })
            .child(deferred(Positioning::Fill, layer))
            .into_element();
        tree.layout(&root, 100., 100., &UiState::default(), &mut motion, &mut text);
        tree.frame().nodes.iter().find(|n| n.name == Some("item")).map(|n| n.id)
    };
    let original = pass(false, true).unwrap();
    assert_eq!(pass(true, false), None);
    assert_eq!(pass(true, true), None);
    assert_ne!(pass(false, true).unwrap(), original);
}
```
Output: replaced_child_of_unplaced_layer: left n2.1 == right n2.1; changed_window_root_key: [n0.1, n1.1] -> [n0.1, n1.1].
