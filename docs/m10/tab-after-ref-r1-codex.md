# TAB-AFTER-REF round 1 · codex

**FAIL. Two IMPORTANT findings.**

1. **Shift+Tab skips the panel when its external invoker belongs to a reversed group.** The expected forward order is second, first (invoker), panel, tail. Shift+Tab from tail landed on second. After splicing at the resolved invoker, `crates/gui/src/focus.rs:1385` reverses child groups. At lines 1397 and 1412 it groups layer stops by declarer. The external panel consequently splits the reversed group into two runs of one child each.
2. **Target validation alone costs quadratic work in layers (class 13).** At `crates/gui/src/focus.rs:1338`, each targeting layer calls `is_below`. At `crates/gui/src/layout/frame.rs:666` that walks the carrier’s ancestors. With n targeting siblings and a shared carrier n layers deep in a separate subtree, every request walks all n ancestors before cycle detection even starts. The check drives Tab and counts that exact predicate separately on the resulting frame. Doubling layers from 32 to 64 increased visits from 288 to 1,088. This diagnostic counts the current algorithm on real frame data. A regression test for a fix should count visits in the live builder. The subsequent splice loop at `crates/gui/src/focus.rs:1377` also scans every placement at each visited node.

The four allowed GUI targets passed all 30 tests, and the issue 184 acceptance test passed, plain and cold. They exercise panic recovery (1), signal writes (2), carrier lifetime and replacement (3/8/19), cycle permutations (4), setter precedence (6), late attachment (9), tracking (10), independent expected orders (11), steady-frame allocation (13), and the modal floor. No additional plausible, nit or out-of-scope findings.

## Full check file

`crates/gui/tests/qa_tabafter_codex.rs` was deleted after both runs.

```rust
use gui::prelude::*;
use gui::{FocusHandle, Modifiers, NamedKey, NodeRef, Positioning, Scenario, deferred, div};

#[test]
fn shift_tab_enters_external_panel_in_a_reversed_group() {
    let [first, second, panel, tail] = std::array::from_fn(|_| FocusHandle::new());
    let name = NodeRef::new();
    let mut s = Scenario::measuring(move || {
        div().child(div().tab_children_reversed(true)
            .child(div().track_focus(first).node_ref(name))
            .child(div().track_focus(second)))
            .child(div().child(deferred(Positioning::Fill, div().track_focus(panel)).tab_after(name)))
            .child(div().track_focus(tail)).into_element()
    }, 200, 200, 1.0).unwrap();
    s.settle().unwrap();
    s.act("focus tail", || tail.focus());
    s.press(NamedKey::Tab, Modifiers { shift: true, ..Default::default() });
    s.settle().unwrap();
    assert!(s.read(|| panel.is_focused()), "Shift+Tab from tail should enter panel; landed on second={}", s.read(|| second.is_focused()));
}

#[test]
fn target_validation_cost_for_a_shared_invoker() {
    let mut counts = Vec::new();
    for n in [16, 32] {
        let name = NodeRef::new();
        let trigger = FocusHandle::new();
        let mut s = Scenario::measuring(move || {
            let mut nested = div().named("carrier").node_ref(name).track_focus(trigger);
            for _ in 0..n {
                nested = div().child(deferred(Positioning::Fill, nested));
            }
            let mut root = div().child(nested);
            for _ in 0..n {
                root = root.child(deferred(Positioning::Fill, div()).tab_after(name));
            }
            root.into_element()
        }, 200, 200, 1.0).unwrap();
        s.settle().unwrap();
        s.act("focus carrier", || trigger.focus());
        s.press(NamedKey::Tab, Modifiers::default());
        s.settle().unwrap();
        let f = s.last();
        let i = f.nodes.iter().position(|v| v.name == Some("carrier")).unwrap();
        let mut probes = 0;
        for layer in f.layers.iter().filter(|l| l.tab_after == Some(name)) {
            assert!(!f.above(i).inspect(|_| probes += 1).any(|node| node == layer.root));
        }
        counts.push((f.layers.len(), probes));
    }
    assert!(counts[1].1 <= 3 * counts[0].1, "target validation (layers, ancestor visits): {counts:?}");
}
```

## Run output (excerpts)

`cargo test --locked -p gui --test qa_tabafter_codex`

```text
test shift_tab_enters_external_panel_in_a_reversed_group ... FAILED
test target_validation_cost_for_a_shared_invoker ... FAILED
Shift+Tab from tail should enter panel; landed on second=true
target validation (layers, ancestor visits): [(32, 288), (64, 1088)]
test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.77s
```

`GUI_COLD_CHECK=1 cargo test --locked -p gui --test qa_tabafter_codex`

```text
test shift_tab_enters_external_panel_in_a_reversed_group ... FAILED
test target_validation_cost_for_a_shared_invoker ... FAILED
Shift+Tab from tail should enter panel; landed on second=true
target validation (layers, ancestor visits): [(32, 288), (64, 1088)]
test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.65s
```
