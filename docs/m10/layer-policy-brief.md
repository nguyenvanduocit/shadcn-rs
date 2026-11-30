# LAYER-POLICY brief (issue 181, D134; orchestrator, 2026-11-30)

This is engine-lane work: a research note, red failure-class tests, a generator edit, Codex + Claude review, cap 3.

## Goal

A run-once overlay can change its layer policy while it is mounted, without remounting its content. The policy covers:
- modal or non-modal;
- the dismiss policy (Escape, outside press);
- the focus scope (trap or not, the restore target);
- the registered Cancel and opener.

The same node keeps form state, focus and scroll.

PORT-overlay found the gap. `Node::layer` (`crates/gui/src/element.rs:1934`) takes a concrete `Layer`, and `Dialog::layer` (`primitives/src/dialog.rs:485`) builds that `Layer` from signals once, at setup. The probe `primitives/tests/overlays.rs::a_mounted_dialog_tracks_its_modal_policy` (ignored) shows the problem: after modal is toggled on a mounted dialog, its accessibility stays non-modal, plain and cold.

## Contract (value or closure, like K4b attributes and RELOCATE's mode)

1. `layer(..)` accepts a value or a closure (`IntoValue<Layer>`, or the existing binding idiom). A closure is a tracked read in the layer-membership phase of the declaring node, the same mechanism RELOCATE uses for `Positioning`. When it changes:
   - The layer stack entry is updated in place, and it keeps the same layer id (ADR-0024).
   - The AccessKit modal flag changes, and only that node goes into the a11y delta (ADR-0021).
   - Hit testing and the inert-outside region follow modality.
   - Turning modal on traps focus. Turning it off releases the trap, and focus does not move.
   - The dismiss stack entry and the Cancel/opener registration are updated, not re-registered.
   - Content is never remounted: 0 setups and 0 unmounts.
2. A panic inside the policy closure leaves the previous policy in force, and it is reported once (class 1).
3. A policy closure that reads a disposed owner's signal is dropped (class 19).
4. The cold check rebuilds from the current policy and must match after every toggle (class 11).

## Tests (red first, plain and `GUI_COLD_CHECK=1`)

- Un-ignore `a_mounted_dialog_tracks_its_modal_policy`. Extend it to check hit testing outside the dialog, the focus trap on and off, and Escape and outside-press dismissal under each policy.
- Class 8: the layer id, the node id and focus are unchanged across four toggles.
- Class 10: a policy that turns dismissal off must still turn it back on through the bound value alone.
- Class 13: a toggle writes O(1) frame and a11y entries, whatever the page size.
- Generator: the structure/identity generator gains a "toggle a bound layer policy" edit, and its referee judges each step against a cold build. A broken variant (an untracked read) must be caught.
- A `-MEASURE` line: a modal toggle gives setups 0, unmounts 0 and bindings 0.

## Files (to claim)

- `crates/gui/src/element.rs`, `crates/gui/src/layer.rs`, and the layer stack, focus scope and dismiss code they reach.
- `crates/gui/src/access.rs`.
- The generator: `crates/gui/src/layout/referee/tests.rs`.
- A new `crates/gui/tests/layer_policy.rs`.

`primitives/src/dialog.rs` and `primitives/tests/overlays.rs` belong to PORT-overlay. Leave the dialog caller to PORT-overlay, and only un-ignore and extend the probe in a coordinated edit.
