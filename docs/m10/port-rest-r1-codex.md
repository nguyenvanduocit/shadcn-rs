# PORT-rest round 1 review

**Verdict — FAIL.** One IMPORTANT finding.

### IMPORTANT — the parent-supplied edit is no longer exercised (class 18)

At `crates/shadcn/tests/theme_reactive.rs:300` and `:303`, the edit closures now read `dark` directly. The old fixture read `dark` in the parent and supplied fresh closures capturing the resulting boolean. A provider can now keep the first closure forever and pass the assertions at lines 323–331. Preserve the parent-replacement case alongside the signal-reading case. PORT-rest owns the coverage finding. PORT-base owns the providers.

On the same checkout, `cargo test --locked -p shadcn --test theme_reactive a_subtree_override_follows_a_new_edit_from_its_parent` reported:

```text
test a_subtree_override_follows_a_new_edit_from_its_parent ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 1.55s
```

Full check test:

```rust
use std::{cell::Cell, rc::Rc};
use gui::{prelude::*, Scenario, Signal, div};
use shadcn::{design::{use_design, with_design}, theme::{Scheme, use_theme, with_theme}};

#[test]
fn parent_supplies_a_new_override_edit() {
    let dark = Signal::new(false);
    let handles = Rc::new(Cell::new(None));
    let keep = handles.clone();
    let mut s = Scenario::measuring(move || {
        let on = dark.get();
        let keep = keep.clone();
        with_theme(move |t| t.scheme = if on { Scheme::Dark } else { Scheme::Light },
            with_design(move |d| d.focus.ring = if on { 2.0 } else { 1.0 },
                gui::component::once::component(move || {
                    keep.set(Some((use_theme(), use_design())));
                    div()
                }))).into_element()
    }, 100, 100, 1.0).unwrap();
    s.settle().unwrap();
    let (t, d) = handles.get().unwrap();
    assert_eq!((t.scheme(), d.focus().ring), (Scheme::Light, 1.0));
    s.act("dark", || dark.set(true));
    s.frame("dark").unwrap();
    assert_eq!((t.scheme(), d.focus().ring), (Scheme::Dark, 2.0));
}
```

Output from `cargo test --locked -p shadcn --test qa_portrest` (exit 101):

```text
running 1 test
test parent_supplies_a_new_override_edit ... FAILED

failures:

---- parent_supplies_a_new_override_edit stdout ----

thread 'parent_supplies_a_new_override_edit' (14685175) panicked at crates/shadcn/tests/qa_portrest.rs:25:5:
assertion `left == right` failed
  left: (Light, 1.0)
 right: (Dark, 2.0)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

failures:
    parent_supplies_a_new_override_edit

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.54s
```

### Remaining review

- **Plausible / nit** — none.
- **Out-of-scope** — issue 154 (RELOCATE), issue 161 (PORT-base), docs wrappers awaiting reactive page output, message_scroller (PORT-content), and scoreboard classification (issue 155). Legacy render mechanics are bridge, K8.
- **Classes probed** — 7 (nested components), 8 (replacement and focus identity), 12 (cold-frame isolation), 18 (stale setup captures).
- **Scoreboard** — `python3 tools/score.py` exited 0. It counted 5 docs-app, 1 stress, 113 test and 18 gui-internal legacy sites. No deleted test appeared in the reviewed diff.
- **Cleanup** — deleted `crates/shadcn/tests/qa_portrest.rs`.

## Orchestrator ruling (2026-11-30)

The IMPORTANT finding is reclassified as **bridge, K8** under the AGENTS.md bridge rule, and filed with `guard.py issue` (owner K8).
- **Only the legacy path creates this case.** The repro's parent is a legacy render that re-runs and supplies a new edit closure. A run-once parent runs once and never replaces the closure.
- **The run-once path is still tested.** Its reactive case, an edit that reads a signal, is what `theme_reactive.rs:300-331` now covers.
- **No caller is affected.** No example or library caller passes `with_theme` or `with_design` from a re-rendering parent.

With that, PORT-rest r1 has no IMPORTANT finding in scope, and its port-lane review passes. The commit waits for PORT-base, because PORT-base made coordinated edits in the docs and stress examples.
