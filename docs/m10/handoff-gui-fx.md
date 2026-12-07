# GUI-FX: handoff (engine lane, cap 3)

Owner: orchestrator. Engineer: Codex via paseo. Build key: `SHADCN_RS_AGENT=GUI-FX`.

The task title also lists blur (274), sticky (300) and the stroke and decoration issues. Those moved to
GUI-FX-BLUR, GUI-STICKY and GUI-FX-STROKE. This task is only the two issues below.

| Issue | Gap | Shape wanted |
|---|---|---|
| 457 | `ScrollHandle::scroll_to` (crates/gui/src/scroll.rs:361) always jumps. | Add a smooth programmatic scroll. It runs on `gui::clock` and the motion system (replay stays deterministic) and honours reduced motion, which makes it a jump. Rules for a running smooth scroll: a later `scroll_to` retargets it from the current position; user input (wheel, drag, key) cancels it; a content resize clamps the target. The frame timing must match a cold rebuild at each step. Keyboard-driven scrolls stay instant, as in Chrome's `behavior: smooth` against keyboard focus scrolls. |
| 424 | `Styled` has no `scale_x` (or `scale_y`). | Add axis scale as a transform: paint or compositor only, with no layout. Animating it must not re-run layout or rebuild the node; the measure counts prove that. Hit testing and the accessibility bounds follow the transformed rect, like the existing scale and rotate. |

The consumers are chatcn research-report, document-viewer (smooth jumps) and runs/computer_view (timeline
fill by `scale_x`). They are follow-ups: do not edit chatcn. List them in the report.

## Rules (AGENTS.md engine lane)

1. **Research.** Write `docs/research-2026-12-07-gui-fx.md`. Use refx `ref_peers` with the input/paint
   areas to see how two or three peers do smooth programmatic scroll (retarget, cancel on input, reduced
   motion) and axis scale, and where each breaks. Cite file:line.
2. **Red tests first.** Write failing tests for each failure class touched, and show them red:
   - a scroll retargeted mid-flight;
   - user input during a smooth scroll;
   - the scroller unmounted mid-flight;
   - a content shrink mid-flight;
   - reduced motion;
   - `scale_x` animated with no layout, setup or binding rise.
3. **Generator.** Extend the scroll/presence seeded generator with smooth scrolls, and judge each step
   against the cold referee.
4. **Testing.** Filter to your tests only, plain and with `GUI_COLD_CHECK=1`. No full suites. Run
   `tools/check.sh <claimed paths>` before handing back. Update `docs/api/gui.txt` if the API changes.
5. **Claims.** Claimed:
   - `crates/gui/src/{scroll.rs, value.rs, style.rs, effects.rs, compositor/, motion.rs, motion/, paint.rs}`
   - `crates/gui/src/element.rs` belongs to GUI-INPUT-EVENTS. If you need it, ask the orchestrator.
     Do not edit it.
   - Edit only with file-edit tools. No /tmp. No commit.

## Report

Write a short report and add an "r1" section here:
- what changed, per issue;
- red-before evidence;
- test counts in plain and cold mode;
- the measure lines;
- the check.sh result;
- the consumer follow-ups.
