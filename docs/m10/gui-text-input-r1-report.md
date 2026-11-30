# GUI-TEXT-INPUT round 1

Issue 190 now passes through the editing-mode setter. A focused field containing
`a` rejects the next key after locking, even when the application sends it
before another frame. Unlocking accepts the next key at the retained selection.
The mounted node and field handle keep their identities.

`read_only`, `input_type`, `placeholder` and `multiline_when` take fixed values
or tracked closures. The existing `multiline()` sets a fixed true value.
The field handle remains the editor's identity. On a text input,
`aria_readonly` and `read_only` replace the same setting. AccessKit derives the
announced state and available actions from the resolved mode. A stale SetValue
request is checked again at dispatch. Read-only and password transitions end
preedit while keeping the committed text and selection.

Each live setting uses D134's retained PhaseBinding with its own tracker.
The normal event route refreshes marked nodes before dispatch. A failed
closure retains its last value and its dependencies. A cold rebuild evaluates
the other settings independently.

## Approved claim extensions

- `crates/gui/src/layout/mod.rs` adds the input bindings field on Extra, its
  initializer and its entry in held_values for cold builds.
- `LayoutTree::resolve_own` in `crates/gui/src/layout/patch.rs` resolves the four settings in the
  Element::Input arm, ends ineligible composition and passes the resolved
  values to the displayed input and measurement leaf.
- `crates/primitives/src/number_field.rs:596` calls `read_only(true)`.

## Reproduction and verification

On the original engine the requested setter signatures first failed to compile.
Running the scenarios against the existing ARIA setter then produced three
runtime failures. The model contained `ab` after locking, preedit survived
the transition, and the mode after a closure panic was writable. The stale
AccessKit SetValue probe also failed before the dispatch guard, replacing
`a` with `late`.

All four text_input_mode scenarios passed plain and with GUI_COLD_CHECK=1.
The dispatch generator exercises four seeds with 48 steps each and checks the
committed text against its own model after every step. Flipping just the mode
in a cloned frame node produces a difference in the cold check's comparator.
The toggle kept setups, unmounts and bindings at zero with zero and 1,000
unrelated siblings. A mode-only frame resolved exactly one node at both sizes.
Targeted Clippy passed with warnings denied.

The two primitive number-field scenarios passed plain and cold. The existing
password masking/cut and screen-reader typing unit tests passed.
`python3 tools/score.py --measure` recorded 52 cases with zero regressions
and zero failed commands on the final run. An earlier run had two failed
commands. The data and form measure harnesses passed on direct retry and
the subsequent full measure run passed. The scoreboard still reports its
shared engine-debt warning and the existing 22-hour-old Vega verdict.

The changes are uncommitted for round-one review.

## Round 2

The red keydown regression observed `ax` after the focused handler locked a
field containing `a` and returned false. Pipeline::route_key now runs the
focused handler, refreshes pending layout work, then invokes the continuation.
InputState::finish_key revalidates the node ID, focus handle, visibility,
disabled state and modal reach before applying the default action. The edit
reads its mode and text geometry from the refreshed frame. Key repeats follow
the same path. Paste is a default key action. IME and AccessKit already refresh
before dispatch and do not run a field callback between the guard and edit.

The regression exercises locking, moving focus and removing the original field
on both ordinary and repeated keys. The seeded generator now changes mode
inside the focused handler as well as between events. An AccessKit SetValue
sent immediately after locking is rejected before another displayed frame.
The TextInput API documents the fallback on a closure's first failed read.

All six scenarios passed plain and cold. Targeted Clippy passed with warnings
denied. The round-two code hunks are Pipeline::route, route_key and refresh
in app.rs, the key methods and KeyTarget in interact.rs, and the TextInput
rustdoc in element.rs.

All 75 tests matching interact and all 16 matching edit passed plain and
cold. The final release measure run recorded 52 cases, zero regressions
and zero failed commands.

## Round 3

The label iterator call at interact.rs:3143 now uses the chain's copied
indices. The five attr_label integration tests compiled and passed plain
and cold.

The engineer stopped under the round-three scope limit. KeyTarget retains
the original field's index, node ID and focus ID. After a handler removes
the field, finish_key receives only the refreshed frame. If a replacement
occupies that index, walking its ancestors can dispatch to unrelated code.
Splitting edit eligibility from propagation addresses blur on a surviving
node. Recovering the dispatch-start ancestor path after removal requires
capturing additional state before the handler runs. The orchestrator has
been asked for the path and liveness decision.

Both external method-reference probes compiled before the API change, making
both compile-fail tests red. Production InputState now exposes neither key
method. The static-frame unit fixtures retain a private, test-only key helper.
Both API tests passed plain and cold after the change. The runtime key/repeat
probe through the public Scenario pipeline passed in both modes.

Architect decision D141 captures the dispatch-start path before the handler.
The continuation checks saved indices by node ID and scans the refreshed
frame once if indices moved. It asks surviving ancestors in original order.
Focus, visibility, enabled state and modal reach govern the default edit or
press. Tab starts from the current focus, including a focus move by the
handler. With no focus it starts at the ring's first stop. Escape, the floor
and window listeners use the current frame.

The new red tests dropped the parent and window calls after blur, left the
dialog open on Escape, and lost the floor and window on seed 0 after removing
the parent. The negative control that bubbled from the current focus called
the other field's parent on seed 0. After removing that mutation, eight
scenarios, 75 interaction tests, and 16 edit tests passed plain and cold.
Targeted Clippy passed. The final scoreboard recorded 52 measure cases with
zero regressions and zero failed commands.
