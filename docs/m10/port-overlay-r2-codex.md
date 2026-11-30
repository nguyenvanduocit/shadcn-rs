# PORT-overlay round 2 verification

**PASS. Both round-1 findings are FIXED.**

1. **FIXED — live modality.** With the open panel's policy set to false, true, false and true, dialog, sheet and drawer each kept the same panel ID and one open layer. Both backdrop visibility and the accessible modal flag followed every change. The visible backdrop retained its ID across toggles. The dialog repro used `.modal(modal)` to pass the live signal. Alert dialog is always modal. Its separate check verified that Escape respected the current veto, the panel retained its ID when the veto changed, and a second Escape dismissed it.
2. **FIXED — tooltip after focus or pointer exit.** Re-enabling while the trigger still held focus or hover showed the tooltip again. Moving focus or the pointer outside while disabled, then re-enabling, kept it closed in both cases.

Both commands exited 0. The temporary `crates/shadcn/tests/qa_portoverlay.rs` was deleted after both runs.

### Plain

```text
$ cargo test --locked -p shadcn --test qa_portoverlay -- --test-threads=1
test a_mounted_alert_dialog_uses_the_current_dismiss_veto ... ok
test mounted_drawer_tracks_modality ... ok
test mounted_sheet_tracks_modality ... ok
test mounted_styled_dialog_tracks_modality ... ok
test reenable_after_focus_left_keeps_tooltip_closed ... ok
test reenable_after_pointer_left_keeps_tooltip_closed ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.12s
```

### Cold

```text
$ GUI_COLD_CHECK=1 cargo test --locked -p shadcn --test qa_portoverlay -- --test-threads=1
test a_mounted_alert_dialog_uses_the_current_dismiss_veto ... ok
test mounted_drawer_tracks_modality ... ok
test mounted_sheet_tracks_modality ... ok
test mounted_styled_dialog_tracks_modality ... ok
test reenable_after_focus_left_keeps_tooltip_closed ... ok
test reenable_after_pointer_left_keeps_tooltip_closed ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.10s
```
