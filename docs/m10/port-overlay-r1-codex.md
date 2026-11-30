# PORT-overlay round 1 review

**FAIL. Two IMPORTANT findings reproduced through public shadcn APIs.**

1. **An open dialog keeps its initial modality.** `crates/shadcn/src/dialog.rs:366` accepts only a boolean, so the caller must sample the signal. The primitive options then return that stored boolean at line 329. The presence builder also samples `has_overlay()` at line 269. Changing the source from false to true leaves the dialog open without its modal backdrop. The existing live-policy test at `crates/primitives/tests/overlays.rs:270` bypasses this path by supplying a tracked options closure directly to the primitive.
2. **A tooltip can reappear after focus has left its trigger.** Disabling the tooltip hides the surface at `crates/shadcn/src/tooltip.rs:175`. When focus moves outside while disabled, the early return at `crates/primitives/src/tooltip.rs:413` skips the close at line 417. Re-enabling the trigger redisplays the stale open tooltip with focus still outside and no pointer interaction.

## Reproduction

Full `crates/shadcn/tests/qa_portoverlay.rs` used for both findings. The temporary file was deleted after the run.

```rust
use gui::{IntoElement, Scenario, ScenarioError, Signal};
use shadcn::dialog;

#[test]
fn mounted_styled_dialog_tracks_modality() -> Result<(), ScenarioError> {
    let modal = Signal::new(false);
    let mut s = Scenario::measuring(
        move || dialog("Settings", |p| p).modal(modal.get()).default_open(true).into_element(),
        640, 480, 1.0,
    )?;
    s.settle()?;
    let backdrop = |s: &Scenario| s.last().nodes.iter().any(|n| n.name == Some("dialog-overlay"));
    assert!(!backdrop(&s));
    assert_eq!(s.open_layers().len(), 1);
    s.act("make the open dialog modal", || modal.set(true));
    s.settle()?;
    assert!(backdrop(&s), "mounted dialog still has no modal backdrop");
    Ok(())
}

#[test]
fn reenable_after_focus_left_keeps_tooltip_closed() -> Result<(), ScenarioError> {
    let enabled = Signal::new(true);
    let outside = gui::FocusHandle::new();
    let mut s = Scenario::measuring(move || {
        gui::div()
            .child(shadcn::tooltip(gui::div().focusable().child("Help"), "Details")
                .enabled_when(move || enabled.get()))
            .child(gui::div().track_focus(outside).focusable().child("Outside"))
            .into_element()
    }, 640, 480, 1.0)?;
    s.settle()?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.settle()?;
    s.locate("Details")?;
    s.act("disable", || enabled.set(false));
    s.settle()?;
    assert!(s.locate("Details").is_err());
    s.act("focus outside", || outside.focus());
    s.settle()?;
    assert!(s.read(|| outside.is_focused()));
    s.act("enable", || enabled.set(true));
    s.settle()?;
    assert!(s.locate("Details").is_err(), "tooltip reopened without hover or focus");
    Ok(())
}
```

Output from `cargo test --locked -p shadcn --test qa_portoverlay` (exit 101):

```text
running 2 tests
test mounted_styled_dialog_tracks_modality ... FAILED
test reenable_after_focus_left_keeps_tooltip_closed ... FAILED

failures:

---- mounted_styled_dialog_tracks_modality stdout ----

thread 'mounted_styled_dialog_tracks_modality' (15735621) panicked at crates/shadcn/tests/qa_portoverlay.rs:17:5:
mounted dialog still has no modal backdrop
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- reenable_after_focus_left_keeps_tooltip_closed stdout ----

thread 'reenable_after_focus_left_keeps_tooltip_closed' (15735622) panicked at crates/shadcn/tests/qa_portoverlay.rs:44:5:
tooltip reopened without hover or focus


failures:
    mounted_styled_dialog_tracks_modality
    reenable_after_focus_left_keeps_tooltip_closed

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.17s
```

## Other checks

The release harness matched D139. Dialog, tooltip and toast open used 12, 4 and 13 bindings respectively, each with zero setups and zero unmounts.

The specified primitive and shadcn suites passed plain and cold. They exercised focus trap and return, dismissal, accessibility relationships, nested drawer state, tooltip timing and placement, toast timing and updates, state retention during exit, required titles and K6 parent brands. The scoreboard exited zero with zero overlay legacy sites. Its cached workspace visual verdict was 22 hours old. No additional plausible, nit or out-of-scope findings.
