# LAYER-POLICY round 1 · codex

**FAIL.** Three IMPORTANT findings reproduced plain and with `GUI_COLD_CHECK=1`.

1. **Releasing the focus scope clears focus from the mounted region.** With no focusable child, the region holds fallback focus. Removing its scope drops its implicit handle in `crates/gui/src/layout/patch.rs:770`. The lost-focus fixup clears focus in `crates/gui/src/focus.rs:1344`. The existing four-toggle test focuses an explicitly tracked child.
2. **Closing restores focus to the superseded target.** The retained scope updates at `crates/gui/src/focus.rs:1458` and skips rebuilding the target list constructed at `crates/gui/src/focus.rs:1503`. Closing reads the saved list at `crates/gui/src/focus.rs:1444`. The check changes the explicit target from A to B while focus stays inside. Closing returns to A.
3. **A modal toggle exceeds the two-entry accessibility budget.** With eight earlier deferred roots, one toggle visited and sent ten entries. `crates/gui/src/access.rs:563` records every parentless root and `crates/gui/src/access.rs:615` queues each one crossing the modal floor. These roots genuinely change hidden state under ADR-0024. Skipping their updates would leave stale accessibility state. The existing size test adds only descendants of one page root.

**Classes probed.** 1 (panic and recovery), 7 (nesting), 8 (identity and focus), 10 (re-enabling dismissal), 11 (cold referee and deliberate untracked read), 13 (toggle cost), 19 (disposed owner). The layer policy, relocation, identity and primitive overlay suites passed plain and cold, including mounted-dialog hit testing, outside dismissal and trap release. The generator rejected the untracked policy read.

**Cleanup.** Deleted `crates/gui/tests/qa_layerpolicy_codex.rs` after both runs and verified its absence.

## Full check file

```rust
use gui::prelude::*;
use gui::{FocusHandle, FocusScope, Layer, Positioning, Scenario, Signal, deferred, div};

#[test]
fn changed_restore_target_is_used_on_close() {
    let (open, swap) = (Signal::new(true), Signal::new(false));
    let (a, b, inside) = (FocusHandle::new(), FocusHandle::new(), FocusHandle::new());
    let mut s = Scenario::measuring(move || {
        let panel = open.get().then(|| deferred(Positioning::Fill,
            div().layer(move || Layer::new().focus_scope(
                FocusScope::trapped().return_to(if swap.get() { b } else { a })
            )).child(div().track_focus(inside))));
        div().child(div().track_focus(a)).child(div().track_focus(b)).child(panel).into_element()
    }, 200, 200, 1.0).unwrap();
    s.settle().unwrap();
    assert!(s.read(|| inside.is_focused()));
    s.act("replace restore target", || swap.set(true));
    s.settle().unwrap();
    assert!(s.read(|| inside.is_focused()));
    s.act("close", || open.set(false));
    s.settle().unwrap();
    assert_eq!(s.read(|| (a.is_focused(), b.is_focused())), (false, true));
}

#[test]
fn removing_scope_preserves_region_focus() {
    let scoped = Signal::new(true);
    let mut s = Scenario::measuring(move || {
        div().child(deferred(Positioning::Fill, div().layer(move || {
            if scoped.get() { Layer::new().modal(true).focus_scope(FocusScope::trapped()) }
            else { Layer::new() }
        }))).into_element()
    }, 200, 200, 1.0).unwrap();
    s.settle().unwrap();
    let before = s.read(gui::focus::focused);
    assert!(before.is_some());
    s.act("release scope", || scoped.set(false));
    s.settle().unwrap();
    assert_eq!(s.read(gui::focus::focused), before);
}

#[test]
fn modal_toggle_with_other_accessible_roots() {
    let modal = Signal::new(false);
    let mut s = Scenario::measuring(move || {
        let mut page = div().role(gui::Role::Group);
        for _ in 0..8 {
            page = page.child(deferred(Positioning::Fill, div().role(gui::Role::Group)));
        }
        page.child(deferred(Positioning::Fill, div().role(gui::Role::Dialog)
            .layer(move || Layer::new().modal(modal.get())))).into_element()
    }, 200, 200, 1.0).unwrap();
    let mut access = gui::access::Accessibility::default();
    let mut text = gui::text::TextSystem::new();
    s.frame("open").unwrap();
    access.update(s.last(), None, 1.0, "qa", &mut text);
    s.act("modal", || modal.set(true));
    s.frame("toggle").unwrap();
    let delta = access.update(s.last(), None, 1.0, "qa", &mut text);
    assert!(delta.nodes.iter().any(|(_, n)| n.is_hidden()));
    assert!(delta.nodes.len() <= 2, "sent {}, visited {}", delta.nodes.len(), access.stats().visited);
}
```

## Plain run

`cargo test --locked -p gui --test qa_layerpolicy_codex`

```text
Finished `test` profile [unoptimized] target(s) in 12.06s
     Running tests/qa_layerpolicy_codex.rs (/Volumes/Build/kiot-builds/cargo-intermediates/83/a4dd867f830591/debug/deps/qa_layerpolicy_codex-100ab0d626a38588)

running 3 tests
test modal_toggle_with_other_accessible_roots ... FAILED
test changed_restore_target_is_used_on_close ... FAILED
test removing_scope_preserves_region_focus ... FAILED

failures:

---- modal_toggle_with_other_accessible_roots stdout ----

thread 'modal_toggle_with_other_accessible_roots' (15360152) panicked at crates/gui/tests/qa_layerpolicy_codex.rs:61:5:
sent 10, visited 10
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- changed_restore_target_is_used_on_close stdout ----

thread 'changed_restore_target_is_used_on_close' (15360151) panicked at crates/gui/tests/qa_layerpolicy_codex.rs:22:5:
assertion `left == right` failed
  left: (true, false)
 right: (false, true)

---- removing_scope_preserves_region_focus stdout ----

thread 'removing_scope_preserves_region_focus' (15360153) panicked at crates/gui/tests/qa_layerpolicy_codex.rs:39:5:
assertion `left == right` failed
  left: None
 right: Some(FocusId(13110175138347088015))


failures:
    changed_restore_target_is_used_on_close
    modal_toggle_with_other_accessible_roots
    removing_scope_preserves_region_focus

test result: FAILED. 0 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.93s

error: test failed, to rerun pass `-p gui --test qa_layerpolicy_codex`
```

## Cold run

`GUI_COLD_CHECK=1 cargo test --locked -p gui --test qa_layerpolicy_codex`

```text
Compiling gui v0.1.0 (/Users/firegroup/projects/shadcn-rs/crates/gui)
    Finished `test` profile [unoptimized] target(s) in 12.02s
     Running tests/qa_layerpolicy_codex.rs (/Volumes/Build/kiot-builds/cargo-intermediates/83/a4dd867f830591/debug/deps/qa_layerpolicy_codex-100ab0d626a38588)

running 3 tests
test changed_restore_target_is_used_on_close ... FAILED
test modal_toggle_with_other_accessible_roots ... FAILED
test removing_scope_preserves_region_focus ... FAILED

failures:

---- changed_restore_target_is_used_on_close stdout ----

thread 'changed_restore_target_is_used_on_close' (15360148) panicked at crates/gui/tests/qa_layerpolicy_codex.rs:22:5:
assertion `left == right` failed
  left: (true, false)
 right: (false, true)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- modal_toggle_with_other_accessible_roots stdout ----

thread 'modal_toggle_with_other_accessible_roots' (15360149) panicked at crates/gui/tests/qa_layerpolicy_codex.rs:61:5:
sent 10, visited 10

---- removing_scope_preserves_region_focus stdout ----

thread 'removing_scope_preserves_region_focus' (15360150) panicked at crates/gui/tests/qa_layerpolicy_codex.rs:39:5:
assertion `left == right` failed
  left: None
 right: Some(FocusId(15366483668897571344))


failures:
    changed_restore_target_is_used_on_close
    modal_toggle_with_other_accessible_roots
    removing_scope_preserves_region_focus

test result: FAILED. 0 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.92s

error: test failed, to rerun pass `-p gui --test qa_layerpolicy_codex`
```
