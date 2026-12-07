# Review brief: GUI-INPUT-EVENTS r1

Engine lane, round 1 of at most 3. This round hunts for findings; later rounds only verify the fixes.

## What the task claims

The task covers issues 562, 585 (gui part), 570, 590 and 591, and implements decision D243 in docs/decisions.tsv
(design note: docs/m10/design-2026-12-07-gui-gaps.md §2). Where D243 and the handoff differ, D243 wins.

The engineer's report is the "r1" section of docs/m10/handoff-gui-input-events.md. The research note is
docs/research-2026-12-07-input-events.md.

- **WheelEvent.modifiers.** The held modifier state fills it. A handler that consumes Ctrl/Cmd+wheel stops the
  scroll, and a plain wheel still scrolls. Pinch and Shift+wheel are out of scope.
- **KeyEvent.repeat.** It replaces Input::KeyRepeat.
- **Key up.**
  - `Div::on_key_up` runs along the focused chain, then the floor. Key up has no default actions.
  - The input log gains an additive v3 line, `keyup <key>`.
  - On Blur, held keys are flushed in press order before the pointer cancel.
  - The winit adapter keeps a pairing table from physical key and device to the logical key at press time, so
    Shift+A down, Shift up, a up releases `A`. The table is cleared on blur.
- **Scenario helpers.** New helpers are `click_with`, `wheel_with`, `key_up` and `hold`; `press` now accepts
  modifiers.
- **Window keys.** `on_window_key` dispatch now visits an index of listener holders that the layout writers
  (layout/place.rs, layout/write.rs) maintain, in place of a scan over every node per key. The modal floor and
  node lifetime still apply.
- **Evidence.**
  - 18 focused tests pass plain and with GUI_COLD_CHECK=1.
  - 5 regressions were red before the fix.
  - The seeded keyboard model is in crates/gui/tests/tab_after.rs.
  - A cost test visits 1 listener with either 0 or 512 extra nodes.
  - The scoped check.sh passes.

## Files

These are the GUI-INPUT-EVENTS claims:

- crates/gui/src/: events.rs, element.rs, window.rs, window/, testing.rs, testing/, app.rs, interact.rs,
  interact/
- crates/gui/src/compositor/: input_log.rs, tests.rs
- crates/gui/src/: engine.rs, engine/turn.rs, layout/frame.rs, layout/place.rs, layout/write.rs, devtools.rs,
  observe.rs, component/tests.rs
- scroll.rs: only `repeat: false` was added, in three test literals
- crates/gui/tests/: dispatch_kinds.rs, text_input_mode.rs, tab_after.rs, k4d_gate.rs
- crates/primitives/: src/navigation_menu.rs, tests/menus.rs
- docs/api/gui.txt

GUI-FX is under review at the same time. It made a few edits that are not part of this review:

- app.rs near lines 434 and 1230 (smooth-scroll close and frame sampling)
- interact.rs near lines 7591-7592
- interact/shown.rs near line 272
- testing/motion_check.rs:151

## Look hardest at

- **Replay determinism.**
  - Old v1/v2 logs still parse.
  - A recorded key-up replays identically, plain and cold.
  - The pairing table cannot make live and replay diverge.
- **Stuck holds.** Look for any path that leaves a key held:
  - focus moves to a node that unmounts;
  - a layer closes while a key is held;
  - the window loses focus during a repeat;
  - a key-up handler panics, re-enters, or disposes its own node.
- **The window-key index.**
  - Holders added, moved, removed or re-keyed by keyed `each`, `show` toggles or layer open and close must
    match a cold rebuild.
  - Paint order and the modal floor must hold.
  - There must be no stale holder after an unmount.
- **The wheel consume rule.**
  - A consumed modified wheel never scrolls, including under compositor-side scrolling.
  - An unconsumed one still does.
- **Scenario helpers.** They restore modifiers even when a handler panics.

## Rules

- **Read-only.** Do not edit source.
- **PoCs.** Put PoCs in `crates/gui/tests/poc_ie_<tag>.rs`, batch them into one file, and delete it afterwards.
- **Cargo.** Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-IE-<cx|cl>`.
- **Tests.** Run filtered tests only, never a full suite. Run each one plain and with GUI_COLD_CHECK=1.
- **IMPORTANT findings.** An IMPORTANT finding needs a code path and a PoC you actually ran. Without a run PoC,
  mark it PLAUSIBLE.
- **Report.** Give the verdict (PASS or FAIL). For each finding give:
  - severity (IMPORTANT or NIT);
  - CONFIRMED or PLAUSIBLE;
  - file:line;
  - the failure scenario;
  - the PoC command and its output.

  Keep it short.
