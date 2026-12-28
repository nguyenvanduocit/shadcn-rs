**Two important findings from static review.**

1. **Finger taps on replaced outside content fail to dismiss non-modal layers.** [interact.rs:4372](crates/gui/src/interact.rs#L4372), [interact.rs:4982–4990](crates/gui/src/interact.rs#L4982). A gone target leaves `p.down` empty and suppresses `outside_modal`. On lift, `on_its_own` is false, so `tap()` returns before `dismiss_outside()`.
   - **Repro:** In [layers.rs:1365](crates/gui/tests/layers.rs#L1365), extend `&PRESSES[..3]` to include the finger case with `modal = false`. The popover remains open.

2. **A gone mouse target still clears text selection and commits IME composition.** [interact.rs:3061–3080](crates/gui/src/interact.rs#L3061), [area.rs:229](crates/gui/src/interact/area.rs#L229). The new guard protects `apply_press_focus()` alone. `finish_composition()` still runs, and `press_text()` receives an empty chain, causing `press_area()` to call `leave_area(None)`.
   - **Repro:** Select text in a dialog’s `SelectionArea`, replace an adjacent button without presenting the replacement, then click its old position. The selection clears despite the absent target. With an active IME preedit, the same press commits it.

I found no other important issues in the table publication, patch, scroll-only, or modal-barrier paths.

Both repros are code-traced and unexecuted, as requested. No builds, tests, or edits.