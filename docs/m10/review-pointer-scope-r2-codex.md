# POINTER-SCOPE round 2 verification

**FAIL. All three original findings are FIXED.** Two public-API checks of the new Late lifecycle failed plain and cold. No further hunt.

| Original finding | Result | Permanent regression in crates/gui/tests/pointer_scope_entry.rs |
|---|---|---|
| 1. Request authorized by previous settle | FIXED | Line 383 covers the same host write, mount and request in one callback and expects the host to keep focus. |
| 2. Unmounted handle erases entry | FIXED | Line 429 covers the same unmount, background press, stale request and successful request for the live field. |
| 3. Tab jumps before the pressed preview | FIXED | Line 511 puts the host stop first, presses the preview background and expects Tab to focus the preview field. |

The three tests were recreated verbatim from the round 1 report. Output from `SHADCN_RS_AGENT=REVIEW-PS-CODEX cargo test -p gui --test repro_pointer_scope`:

```text
test nonexistent_target_preserves_entry ... ok
test previous_settle_cannot_authorize_late_request ... ok
test tab_from_pressed_background ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.32s
```

Same command with `GUI_COLD_CHECK=1`:

```text
test previous_settle_cannot_authorize_late_request ... ok
test nonexistent_target_preserves_entry ... ok
test tab_from_pressed_background ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.33s
```

## New Late lifecycle findings

1. **IMPORTANT, systemic, class 37.** Two unpublished requests enter an untouched preview. The second write reads the provisional first target as `from` (focus.rs:1079), overwrites its pending validation (focus.rs:1099), then rolls back to that unvalidated first target via Restore (focus.rs:1948–1952), which bypasses scope authorization (focus.rs:1136). Expected no focus. Actual first field focused.
2. **IMPORTANT, systemic, class 37.** A request followed immediately by blur can survive a settle with the target absent. A later mount of the host target then erases entry into the preview. The None write leaves `late` intact (focus.rs:1093–1116). A matching settle key and unchanged final focus can skip its cleanup (focus.rs:1967–1973). Once the target appears, the accepted branch applies its chain with focus still empty (focus.rs:1943–1955). Expected the preview field to accept focus. Actual no focus. The repro establishes survival across settle and later use. The steady-state fast path gives the record no time limit.

Window focus reads and writes use the current window's salt (focus.rs:836–849) and window teardown removes its entry (focus.rs:785–790). The press path sets `located` (focus.rs:1156), suppressing the accepted request's later write to `here` (focus.rs:1954). These are source observations.

### Full repros for the new findings

```rust
use gui::app::Scenario;
use gui::prelude::*;
use gui::{FocusHandle, div};

#[test]
fn two_unpublished_requests_cannot_enter_a_preview() {
    let (a, b) = (FocusHandle::new(), FocusHandle::new());
    let shown = gui::Signal::new(false);
    let mut s = Scenario::measuring(move || div().pointer_focus_scope()
        .child(gui::component::show(move || shown.get(), move || div()
            .child(div().size(40.).track_focus(a))
            .child(div().size(40.).track_focus(b)))), 200, 200, 1.).unwrap();
    s.settle().unwrap();
    s.act("mount both and request both", || {
        shown.set(true);
        a.focus();
        b.focus();
    });
    s.settle().unwrap();
    assert_eq!(s.read(gui::focus::focused), None, "first = {:?}", a.id());
}

#[test]
fn blurred_absent_request_expires_before_later_mount() {
    let (inside, later) = (FocusHandle::new(), FocusHandle::new());
    let shown = gui::Signal::new(false);
    let mut s = Scenario::measuring(move || div()
        .child(div().size(100.).pointer_focus_scope().child(div().size(40.).track_focus(inside)))
        .child(gui::component::show(move || shown.get(), move || div().size(40.).track_focus(later))),
        200, 200, 1.).unwrap();
    s.settle().unwrap();
    s.click(80., 80.);
    s.settle().unwrap();
    s.act("request absent field then blur", || {
        later.focus();
        gui::focus::set_focus(None, false);
    });
    s.settle().unwrap();
    s.act("later mount without requesting focus", || shown.set(true));
    s.settle().unwrap();
    s.act("request entered field", || inside.focus());
    s.settle().unwrap();
    assert_eq!(s.read(gui::focus::focused), Some(inside.id()));
}
```

Plain output excerpts (exit 101):

```text
---- blurred_absent_request_expires_before_later_mount stdout ----
assertion `left == right` failed
  left: None
 right: Some(FocusId(262144))
---- two_unpublished_requests_cannot_enter_a_preview stdout ----
assertion `left == right` failed: first = FocusId(196608)
  left: Some(FocusId(196608))
 right: None
test result: FAILED. 3 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.36s
```

Cold output excerpts (exit 101):

```text
---- two_unpublished_requests_cannot_enter_a_preview stdout ----
assertion `left == right` failed: first = FocusId(65536)
  left: Some(FocusId(65536))
 right: None
---- blurred_absent_request_expires_before_later_mount stdout ----
assertion `left == right` failed
  left: None
 right: Some(FocusId(196608))
test result: FAILED. 3 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.39s
```

Deleted the temporary repro target after verification.
