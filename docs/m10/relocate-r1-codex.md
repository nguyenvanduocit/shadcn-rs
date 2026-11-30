# RELOCATE round 1 · Codex

**FAIL.** Two IMPORTANT findings reproduced both plain and with `GUI_COLD_CHECK=1`.

1. **Class 7 — an inline wrapper drops a direct deferred child.** The control renders a named panel through inline → floating → inline. Wrapping the same declaration in `deferred(InFlow, child)` loses the panel on the first frame. In `crates/gui/src/layout/patch.rs:1304` the projection still has kind `Deferred`. At line 1416 the layer pass receives the original declarations and skips the docked outer declaration at line 435. The in-flow pass skips the projected inner declaration at line 1421 (also line 1470 on a mismatch). Neither pass emits the child. The cold frame agrees with the omission. The explicit panel assertion catches it.
2. **Class 13 — each flip rewrites every preceding sibling.** The panel is last in a typed column of fixed-height siblings. With 4 siblings, lift and dock each write 6 frame nodes. With 64, each writes 66. The transfer sets the global structure flag at `crates/gui/src/layout/patch.rs:1359`, which selects `Write::All` at `crates/gui/src/layout/write.rs:234`. The count comes from `crates/gui/src/layout/place.rs:132`. The zero-setup measure misses this work.

Classes probed were 1 (placement panic recovery), 7 (nesting), 8 (identity), 10 (tracked mode), 11 (referee and cold comparison), and 13 (cost). The existing relocate, components and k4green_identity suites passed all 31 tests in each mode. No additional plausible, nit or out-of-scope findings.

The layout referee suite passed 11 tests in each mode, including the seeded generator and its broken variants. One existing test was ignored.

## Check tests

Both tests ran from `crates/gui/tests/qa_relocate_codex.rs`. I deleted the file after the runs and verified its absence.

```rust
use gui::prelude::*;
use gui::{Positioning, Scenario, Signal, deferred_at, div};

fn placed_on_flip(siblings: usize) -> (u64, u64) {
    let floating = Signal::new(false);
    let mut s = Scenario::measuring(move || {
        gui::column(|c| {
            for _ in 0..siblings {
                c.hug(div().height(1.0));
            }
            c.hug(deferred_at(move || if floating.get() {
                Positioning::Fill
            } else {
                Positioning::InFlow
            }, div().height(2.0)));
        }).into_element()
    }, 200, 200, 1.0).unwrap();
    s.frame("inline").unwrap();
    s.act("lift", || floating.set(true));
    let lift = s.frame("floating").unwrap().visits.placed;
    s.act("dock", || floating.set(false));
    (lift, s.frame("docked").unwrap().visits.placed)
}

#[test]
fn flip_at_end_preserves_cost_with_unmoved_siblings() {
    assert_eq!(placed_on_flip(4), placed_on_flip(64));
}

#[test]
fn inline_wrapper_preserves_a_direct_deferred_child() {
    for wrap in [false, true] {
        let floating = Signal::new(false);
        let mut s = Scenario::measuring(move || {
            let child = deferred_at(move || if floating.get() {
                Positioning::Fill
            } else {
                Positioning::InFlow
            }, div().named("panel").size(10.0));
            div().child(if wrap {
                gui::deferred(Positioning::InFlow, child).into_element()
            } else {
                child.into_element()
            }).into_element()
        }, 200, 200, 1.0).unwrap();
        for up in [false, true, false] {
            s.act("mode", || floating.set(up));
            s.frame("panel").unwrap();
            assert!(s.last().nodes.iter().any(|n| n.name == Some("panel")),
                "panel missing: wrap={wrap} floating={up}");
            assert_eq!(s.last().layers.len(), usize::from(up));
        }
    }
}
```

## Plain run

`cargo test --locked -p gui --test qa_relocate_codex`

```text
running 2 tests
test flip_at_end_preserves_cost_with_unmoved_siblings ... FAILED
test inline_wrapper_preserves_a_direct_deferred_child ... FAILED

failures:

---- flip_at_end_preserves_cost_with_unmoved_siblings stdout ----

thread 'flip_at_end_preserves_cost_with_unmoved_siblings' (15059717) panicked at crates/gui/tests/qa_relocate_codex.rs:27:5:
assertion `left == right` failed
  left: (6, 6)
 right: (66, 66)

---- inline_wrapper_preserves_a_direct_deferred_child stdout ----

thread 'inline_wrapper_preserves_a_direct_deferred_child' (15059719) panicked at crates/gui/tests/qa_relocate_codex.rs:49:13:
panel missing: wrap=true floating=false
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    flip_at_end_preserves_cost_with_unmoved_siblings
    inline_wrapper_preserves_a_direct_deferred_child

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.88s

error: test failed, to rerun pass `-p gui --test qa_relocate_codex`
```

## Cold run

`GUI_COLD_CHECK=1 cargo test --locked -p gui --test qa_relocate_codex`

```text
running 2 tests
test inline_wrapper_preserves_a_direct_deferred_child ... FAILED
test flip_at_end_preserves_cost_with_unmoved_siblings ... FAILED

failures:

---- inline_wrapper_preserves_a_direct_deferred_child stdout ----

thread 'inline_wrapper_preserves_a_direct_deferred_child' (15059720) panicked at crates/gui/tests/qa_relocate_codex.rs:49:13:
panel missing: wrap=true floating=false
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- flip_at_end_preserves_cost_with_unmoved_siblings stdout ----

thread 'flip_at_end_preserves_cost_with_unmoved_siblings' (15059718) panicked at crates/gui/tests/qa_relocate_codex.rs:27:5:
assertion `left == right` failed
  left: (6, 6)
 right: (66, 66)


failures:
    flip_at_end_preserves_cost_with_unmoved_siblings
    inline_wrapper_preserves_a_direct_deferred_child

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.90s

error: test failed, to rerun pass `-p gui --test qa_relocate_codex`
```

## r2 verify

**PASS.** Both round-one repros passed plain and with `GUI_COLD_CHECK=1`.

- **Class 7 — FIXED.** The directly nested panel appeared on the first frame and stayed present through lift and dock. The wrapped and unwrapped cases both showed 0, 1 and 0 layers across the three frames.
- **Class 13 — FIXED.** With 4, 64 and 1,024 preceding siblings, lifting the last panel wrote exactly 2 frame nodes and docking it wrote exactly 2. Both runs reported `[(2, 2), (2, 2), (2, 2)]` for (lift, dock).

In each mode, 7 relocate, 20 components, 8 k4green_identity and 12 layout referee tests passed. One pre-existing referee test remained ignored. I deleted the temporary QA file and verified its absence.
