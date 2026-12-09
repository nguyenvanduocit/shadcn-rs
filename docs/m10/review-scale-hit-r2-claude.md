# SCALE-HIT review, Claude (first Claude review, on the round-2 tree)

**SCALE-HIT r2, Claude review: verdict FIX**

Two IMPORTANT findings, both reproduced plain and with `GUI_COLD_CHECK=1`. The repro file `crates/gui/tests/repro_scale_hit_claude.rs` is deleted; `ls crates/gui/tests | grep repro_` returns nothing.

## IMPORTANT

**I1. A scaled trigger's layer is placed against the frame shown before, so it sits in the wrong place for one frame. The round's regression test asserts that wrong value.** Class: architectural (failure classes 26 and 11). Root cause: there are two sources of truth for where an anchor is.

Code path:
- `interact.rs:1638-1655` (`show`, `remember_anchors`) copies the last presented frame into `UiState.anchor_snapshot`.
- `layout/mod.rs:180-185` (`anchor_rect`) prefers that snapshot.
- `interact/shown.rs` `AnchorSnapshot::affine_rect` takes the corner, size and matrix from the presented frame, not from the frame being laid out.
- The callers are `layout/write.rs:504-569` (declarer, part and span anchors) and `layout/layers.rs:156-160` and `:573-583`.
- Only a node that has a hit record and a non-identity matrix takes this path. Every other anchor uses `laid_painted_rect` on the current frame, which shows the correct value for the same move.

The repro uses a bottom/start layer under a 100 px trigger at (40, 30) with a top-left origin. Output was the same in both modes:
```
REPRO scale: first frame showing scale 0.25 has popup at (40.0, 80.0); trigger bottom 55
REPRO scale settle 0: popup (40.0, 55.0) causes [] layout changes 1 painted 1
  left: (40.0, 80.0)  right: (40.0, 55.0)        --- FAILED
REPRO move: first frame showing the moved trigger has popup at (40.0, 80.0); trigger bottom 110
REPRO move settle 0: popup (40.0, 110.0) causes [] layout changes 1 painted 1   --- FAILED
REPRO regression scenario open frame (trigger already at 0.25, bottom 55): (40.0, 80.0)
REPRO regression settle 0: popup (40.0, 55.0) ...  "the popup does not jump after it opened" --- FAILED
REPRO unscaled first frame after move: (40.0, 160.0); expected 160   ok (control)
```

What this shows:
- **A visible jump.** In the move case the popup covers the trigger for one frame, then jumps. Each change also costs an extra layout and paint with no cause.
- **The regression test locks in the stale frame.** `presented_routing::scaled_anchor_opens_at_the_visible_trigger_edge` asserts y=80 in a frame that already shows the trigger at scale 0.25 (bottom 55). One frame later the popup moves to 55.
- **The cold check cannot catch it.** It reuses the same `UiState` snapshot, so it agrees with the stale placement. A rebuild from scratch would give 55.
- **The generator cannot catch it either.** `clip.rs` `compare_scaled_anchors` always presents the pose before it opens the layer. It never changes the pose in the same turn as opening, or while the layer is open.

Direction: place the anchor against the frame being laid out, as CSSOM `getBoundingClientRect` does after style and layout. `laid_painted_rect` already composes scroll, sticky and transforms. Then remove the snapshot from `UiState`.

**I2. Closing a host dialog loses focus instead of returning it into a preview the user had entered.** Class: architectural (failure class 37, also 10).

Code path, in `focus.rs` `set_focus` (around lines 1028-1060):
1. The user clicks a field F inside a `pointer_focus_scope` S. `keyboard_entry` becomes S.
2. A host window shortcut opens a modal layer with a restoring `FocusScope`. The listener is eligible because its own scope is None. Focus moves from S to the dialog, which clears `keyboard_entry`.
3. On close, the restore goes through `engine_focus` to `set_focus(F)`. It is refused, because the entry is None and the dialog's scope is not S.
4. Focus ends at None.

Repro: `restore_trace(scoped)` puts a 40 px focusable inside a 100 px wrapper, with a host F2 window key that opens `Layer::new().modal(true).focus_scope(FocusScope::new().trapped(true))`. Output was the same in both modes:
```
REPRO restore without scope: field focused true, focus Some(FocusId(65536)) (field FocusId(65536))
REPRO restore with pointer_focus_scope: field focused false, focus None (field FocusId(65538))
test result: FAILED. 0 passed; 1 failed
```

This breaks existing behaviour (the dialog pattern's return of focus to where it was) for both chatcn previews that now use the scope. Moving focus to a modal layer ends the entry, and restoring focus to the scope does not bring it back.

Direction: keep the entry when focus moves to a layer or a host dialog. Only a press outside S or Tab out of S should end it. Alternatively, exempt the engine's own restore and `return_to` path from the refusal and refuse only focus requests from app code.

## PLAUSIBLE (not run)

- **The stale layer may stay longer outside `Scenario`.** `remember_anchors` requests no frame. In the live loop, the correcting relayout seen in "settle 0" may not happen until something else marks layout dirty.
- **Layout now depends on when a presentation arrived** (failure class 23). Which presented frame was current when layout ran decides where the layer goes, so the live run and replay can differ.
- **Focus can land inside a subtree hidden from assistive technology.** `device_switcher.rs:618` and `version_timeline.rs:199` keep `aria_hidden(true)` while their controls can now take focus. ARIA does not allow focusable content under `aria-hidden`.
- **The entry outlasts its reason** (class 37, minor). A press on preview background with nothing focusable sets the entry, and it allows focus requests from app code into the preview until the next press anywhere.
- **Nested scopes** (class 7). The check reads only the nearest scope. With focus in an inner scope, the outer scope's window listeners and its remaining Tab stops are skipped.

## NIT

- `HitKeys` is now an `Rc`. After `route` (`interact.rs:1684-1688`) the snapshot shares that `Rc`, so the next `fill` copies the whole keys vector through `make_mut`. Not measured.
- `Placed::to_painted_window` reads the transform of the frame being laid out, while the point in `PointerOutside` is in presented coordinates. The two agree at rest.
- `compare_scaled_anchors` has no deliberately broken variant. The hit half of the generator has one.

## OUT-OF-SCOPE (filed with `guard.py issue`, SCALE-HIT-FOLLOW, systemic)

`tooltip.rs:670-676`, `navigation_menu.rs:645-652` and `select.rs:912-935` still compare `window_position` with the untransformed `Placed::to_window`. This is the same bug class as the context-menu veto this round fixed.

## Focus area (3): generator and referee independence

- **Hit referee: independent.** `compare_scale_edits` inverts the declared scale, angle and pivot in double precision. It reads neither the hit boxes nor the property tree, the matrix-stripped variant misses, and the old-snapshot check is sound.
- **Anchor referee: independent, but it cannot see I1.** It derives positions from the two basis vectors and reads the real panel box. The generator's order and the cold check's shared snapshot hide the defect.

## Failure classes probed

- **Found:** 11, 26, 37 and 10 (the findings above).
- **Read, with only minor findings:** 7 (nesting), 23 (replay) and 13 (allocation).
- **Read, no finding:**
  - 1 (panic): the new focus and entry paths run no user code.
  - 2 (re-entry): the round's test calls `focus()` inside a callback, and I checked that path by reading.
  - 3 (disposal): an entry left pointing at an unmounted scope is a stale, unique `NodeId`, so it does no harm.

A possible new class, if the owner prefers it over 37: "a permission revoked by a temporary owner." It asks whether a state's guard, once a temporary holder takes the state, still lets the original holder's way back through. The example is I2.

**Commands run:** `SHADCN_RS_AGENT=SCALE-REVIEW-CLAUDE cargo test -q -p gui --test repro_scale_hit_claude review_ -- --nocapture --test-threads=1`, once plain and once with `GUI_COLD_CHECK=1`.

Files referenced:
- /Users/firegroup/projects/shadcn-rs/crates/gui/src/interact/shown.rs
- /Users/firegroup/projects/shadcn-rs/crates/gui/src/layout/mod.rs
- /Users/firegroup/projects/shadcn-rs/crates/gui/src/layout/write.rs
- /Users/firegroup/projects/shadcn-rs/crates/gui/src/focus.rs
- /Users/firegroup/projects/shadcn-rs/crates/gui/tests/presented_routing.rs
- /Users/firegroup/projects/shadcn-rs/crates/gui/src/clip.rs
- /Users/firegroup/projects/shadcn-rs/docs/issues.tsv


## Round 3 (verify only)

**SCALE-HIT r3 verify, Claude: verdict PASS**

Both findings are fixed. I found no IMPORTANT regression in the cases you asked about: a scrolled trigger, a sticky trigger, and an open layer whose trigger does not move.

## Verification of the round-1 findings

I rebuilt `crates/gui/tests/repro_scale_hit_claude.rs` and ran `SHADCN_RS_AGENT=SCALE-REVIEW-CLAUDE cargo test -q -p gui --test repro_scale_hit_claude review_ -- --nocapture --test-threads=1` once plain and once with `GUI_COLD_CHECK=1`. Both runs printed the same output:

```
REPRO restore without scope: field focused true, focus Some(FocusId(65536)) (field FocusId(65536))
REPRO restore with pointer_focus_scope: field focused true, focus Some(FocusId(65538)) (field FocusId(65538))
REPRO scale: first frame showing scale 0.25 has popup at (40.0, 55.0); trigger bottom 55
REPRO move: first frame showing the moved trigger has popup at (40.0, 110.0); trigger bottom 110
REPRO regression scenario open frame (trigger at 0.25, bottom 55): (40.0, 55.0)
REPRO scrolled sticky=false scale=0.5: rest (20.0, 70.0), after scroll_to 30: (20.0, 40.0), after wheel (offset 46): 24
REPRO scrolled sticky=false scale=1: rest (20.0, 80.0), after scroll_to 30: (20.0, 50.0), after wheel (offset 46): 34
REPRO scrolled sticky=true scale=1: rest (20.0, 80.0), after scroll_to 100: (20.0, 20.0), after wheel (offset 116): 20
test result: ok. 7 passed; 0 failed
```

- **I1 (stale layer anchor): FIXED.**
  - The popup now sits under the trigger as it is shown, in the same frame, after a scale change, after a move, and when opening and rescaling happen in one turn.
  - It does not jump in the frames after that: all three later frames showed 0 layout changes and 0 repaints.
  - The round's test `presented_routing::scaled_anchor_opens_at_the_visible_trigger_edge` now asserts `[(40, 55), (40, 55), (40, 110)]` for open, the next frame and a move while open. That covers my scenario.
- **I2 (focus restore into an entered preview): FIXED.**
  - Closing the host dialog now gives focus back to the field inside the preview, the same as without a scope.
  - `focus_chain::host_dialog_restores_focus_into_an_entered_preview` covers my trace in three variants: without a scope, with a scope and implicit restore, and with a scope and an explicit `return_to`.

## Regression check of the round-3 change

- **Scrolled trigger:** the popup follows a programmatic `scroll_to` (y=50) and a wheel scroll run by the compositor (offset 46 gives y=34).
- **Scaled trigger inside a scroller:** the popup is at 70 at rest, 40 after `scroll_to`, and 24 after the wheel. All three match the scaled, scrolled bottom edge.
- **Sticky trigger:** the popup stays at y=20 under the trigger stuck to the top of the scroll area, both after `scroll_to` and after the wheel.
- **Trigger that does not move:** an open layer did no work across three frames.

The first scroll run gave x=8 against the window's left edge. That comes from my fixture, not the code: with the scroller moved 20 px in, x is exactly 20.

The repro file is deleted (`ls crates/gui/tests | grep -c repro_scale` prints 0).
