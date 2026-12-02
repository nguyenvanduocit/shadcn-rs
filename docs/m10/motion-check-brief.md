# MOTION-CHECK: a referee that finds motion glitches by itself (the user, 2026-12-02)

**Why.** The user saw glitches by eye that no test caught.
- **Modal backdrop.** It reappeared 2–5 frames after its exit ended, and its blur popped in on open.
- **Menus.** Dropdown and context menus flashed back for one frame at 150 ms after close (GUI-BACKDROP).
- **Sonner.** It glitches when the pointer hovers its stack; not yet characterised.

The user asked whether a script can find such issues. This task builds that script and makes it part of the local
gates.

**Lane: engine.** The referee is a gui verification contract (ADR-0023, ADR-0028).

## The referee

Its input is a docs-app page plus a scripted or seeded interaction: pointer move, enter or leave, press, key, open,
close, re-open during exit, resize. It renders headless at display rate, captures every UI frame and every
compositor-only frame (the `Scenario::at` / `compositor_frame` path), and checks these invariants on every frame:

1. **Rest equals cold.** Once no transition, animation or exit is pending, the shown frame is pixel-equal, within
   the documented GPU tolerance, to a cold rebuild of the same state at the same clock. The cold rebuild must be
   independent (class 11). Show that it catches the GUI-BACKDROP ghost with that fix reverted.
2. **No flash.** No region changes in one frame and returns to its earlier pixels in the next (A→B→A), unless a
   declared animation explains it.
3. **No pop.** While a declared transition runs, the animated property follows its curve:
   - opacity, blur strength, transform and the box move monotonically and continuously;
   - a one-frame jump larger than the curve allows is a failure.

   Read the declared animations from the engine's motion records, so the referee knows what should move.
4. **A compositor frame equals a UI frame.** A compositor-only frame at time t equals the frame the UI path would
   draw at t.

Each failure reports the page, the interaction, the seed, the frame time, the invariant, and a PNG strip of the
frames around it, under `target/motion-check/`.

## The generator

Write seeded interaction sequences over the docs pages that have motion: overlays, menus, tooltip, hover card,
sonner, accordion, collapsible, tabs, carousel, drawer, sheet, switch, and every page with a hover style. Put the
times at the hard points: exactly at a deadline, one frame before and after, mid-transition, and re-entry during an
exit. A failing seed becomes a pinned regression test. This extends the presence and motion generator; don't write a
second one.

## Targets (first catches)

- **The Sonner hover stack.** The referee must catch it before anyone fixes it. Then characterise it: expand and
  collapse of the stack on hover, gaps, the z-order, and the timers pausing. Fix it in the lane that owns the cause:
  gui (engine) or shadcn sonner (port).
- Run the referee over every docs page with motion. Record each finding as an issue, or fix it here if it is in the
  referee's own engine area.

## Gates

- A command runs the referee over all motion pages in bounded time, for example
  `cargo test -p shadcn --test motion_check` or `docs --motion-check`. Register it in `tools/check.sh` or
  `score.py` as the owners agree. Ask the orchestrator.
- The referee catches each known glitch with its fix reverted:
  - the GUI-BACKDROP ghost;
  - the blur pop;
  - the menu flash at 150 ms;
  - the Sonner hover issue.

  Show red, then green, for each (class 28).
- Engine lane: write a research note on how Chromium tests this (cc pixel tests, animation tests, the
  `--enable-pixel-output-in-tests` and WPT reftests for animations) and on Flutter's golden and animation tests. Use
  refx and read two peers at most. Write the red tests first, then get a Codex + Claude review.

Don't commit.

## Round 1 evidence

Run `tools/check.sh --motion` for the gallery. To replay one page, use
`MOTION_CHECK_PAGE=drawer cargo test -p shadcn --example docs motion_check_docs_pages -- --nocapture`.
The driver visits the 85 registered pages with seed 17. Each page stops at its first
failed invariant; other pages still run. The gallery runs locally with and without
`GUI_COLD_CHECK=1`. The ordinary pre-commit gate awaits a green corpus.

The blur test renders separate backdrop and tint recordings to reproduce the old two-draw
path. The menu and dialog test removes the retained-exit flag from a copy of the real
commit. The referee rejects the split blur sample and both terminal frames (150 and 64 ms)
and accepts the fixed frames. The presence generator now samples refreshes plus both sides
of its declared deadline. Three isolated pixel tests and all 22 presence tests passed
plain and cold.

The initial A→B→A predicate also reported moving text and edges. It produced 33 ms
strips for accordion, alert-dialog, attachment, button, carousel, context-menu, dialog,
drawer, dropdown-menu, marker, popover, spinner, switch, tooltip and trace, and a 50 ms
strip for sheet. None of those flash verdicts survives the per-pixel comparison with
the declared cold pose. The cold paint is captured inside the live paint turn, before
stage and measurement callbacks. A synthetic single-refresh local flash still fails
while the neighboring region moves.

Five comparisons of a compositor-only frame with a UI frame at the same clock failed in
both gallery runs. Each filename below is under `target/motion-check/`. Counts include
pixels with at least one channel more than two levels apart.

| Page | Pixels | Maximum channel difference | Issue line | Strip |
|---|---:|---:|---:|---|
| Alert dialog | 130 | 112 | 284 | `alert-dialog-enter-17-200000000-previous-commit-ui.png` |
| Dialog | 1996 | 116 | 285 | `dialog-enter-17-200000000-previous-commit-ui.png` |
| Drawer | 788 | 10 | 286 | `drawer-enter-17-16666666-previous-commit-ui.png` |
| Sheet | 4385 | 10 | 287 | `sheet-exit-17-833333345-previous-commit-ui.png` |
| Sonner | 4190 | 223 | 283 | `sonner-enter-17-850000006-previous-commit-ui.png` |

Sonner's original same-clock hover changed the image at 450 ms (issue line 282,
`sonner-hover-stack-17-450000000-pop.png`). The SONNER-HOVER port now passes that
assertion. The pinned scenario continues through the animation and finds the separate
850000006 ns mismatch above.

## Round 2 gate

At each tick the referee keeps the previous commit's display lists and
evaluates the declared keyframes and transitions at the new clock. For UI
paint and layout runs it samples a fork before delivering timers. A signed
per-property comparison uses the analytic change over the sample interval.
Blur and tint are checked against a CPU blend of the clear and fully
filtered images at the declared opacity. A moving box with a white interior
injected for one refresh fails at 32 ms, including with an independently
animating sibling.

The previous-commit comparison also checks node identity and order, writes
since paint, delivered mail, viewport, caret visibility and changes to UI
paint or layout properties. A no-op timer at a zoom deadline still exposes
the edge jump. A pending fill write can paint its new color.

`tools/check.sh --motion` runs the debug docs harness. Release builds omit
the cold-fork instrumentation. The four engine regressions can be replayed
with `cargo test -p shadcn --example docs motion_check -- --ignored`.
Rows 283–285 cover fractionally placed edges snapping when a motion record
retires. Row 286 covers the drawer's partially visible effect region during
the slide. In the ordinary run each exception matches its page, seed,
interaction, timestamp and invariant. A different failure still fails the gate.
The sheet's subtree retirement (row 287) changes UI state. Compare its old
commit with its own declared projection; compare it with the new UI commit
only while their structures and inputs match.

The gallery reaches the sheet retirement without a mismatch. Combobox,
popover and sheet change their caret pixels at the blink phase boundary.
Reasoning, subagent and terminal inherit a hover color from an ancestor's
transition. The fork samples both paint inputs. For menu re-entry, a pending
write at an unchanged clock can retarget the transition. The resulting UI
recording anchors the next interval. The image history uses the recording
at a commit boundary and the independently sampled neighbor to distinguish
moving edges from an undeclared flash. Superseded strips from these cases
have been cleared.

Enable the default check after Codex and Claude verify the referee, the
four engine regressions pass without exemptions, and the complete gallery
passes plain and cold at the recorded workload. Record wall time at that
switch. Keep the same-clock Sonner hover assertion active throughout.

Round 2 ran all 85 pages at seed 17. The plain gallery and Sonner hover
passed in 416.78 s. The cold run passed in 464.87 s. The plain gate also
spent 4 min in the build queue and compilation. These wall times include
competing local builds. The four ignored tests reproduced precisely the
four issue strips when run explicitly. The GUI tests cover the split
backdrop, the two retained-exit deadlines and the old same-clock stack
layout through `check_motion_tick`, with each mutation toggled off and on.

The Sonner fixture uses the two simultaneous changes in
`0d5c8aac:crates/shadcn/src/sonner.rs`: the parent switches from row to
column and the back surface switches from absolute to relative positioning.
The old docs binary failed on hover at 450 ms plain and cold, as recorded in
`docs/m10/motion-check-review-codex.md`. Cargo subsequently rebuilt
`docs-96a05afd3044dd82` at the same path. Its test list now includes the
round 2 endpoint cases, and its Sonner hover test passes in both modes.
The historical end-to-end red is the reviewer's run. The GUI fixture
exercises the old layout with the round 2 referee.
