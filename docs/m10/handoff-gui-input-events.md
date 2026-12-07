# GUI-INPUT-EVENTS: handoff (engine lane, cap 3)

Owner: orchestrator. Engineer: Codex via paseo. Build key: `SHADCN_RS_AGENT=GUI-INPUT-EVENTS`.

## Scope: the gui half of the issues below

The chatcn consumers listed with each issue are follow-ups. Do not edit chatcn. Each consumer goes into
the report, and the orchestrator re-homes it.

| Issue | Engine gap | Consumer (follow-up, not this task) |
|---|---|---|
| 562, 585 (gui part) | `WheelEvent` carries no modifiers, so Ctrl/Cmd+wheel cannot zoom while a plain wheel keeps scrolling. Add the modifiers and the pointer position the zoom anchors at. A handler that consumes a Ctrl+wheel must stop the scroll; a plain wheel still scrolls. Pinch-zoom on a trackpad arrives as Ctrl+wheel on macOS, like in Chrome. | knowledge/embedding_map: zoom anchored at the pointer; the points layer is not rebuilt on each pan step |
| 570 | No key release and no repeat flag. Add a key-up handler and `repeat` on key events. A key held while focus moves away, or while the window loses focus, must still deliver a release (or a cancel) to the node that got the press. No stuck "held" state. | computer_use/sensitive_action_gate: real Space/Enter hold to confirm |
| 590 | `Scenario` cannot click with modifiers. Add a Scenario click (and key) with modifiers, built on the same dispatch path as a real event. | span-annotator: shift-click extend test |
| 591 | No window-level key handler a component can register. Add a scoped registration that lives as long as the component (disposed on unmount). It runs after the focused path declines the key, and it respects the layer stack and focus scopes: a modal layer blocks handlers registered beneath it. | pairwise-vote: keys 1-4 without focus |

## Rules (AGENTS.md engine lane)

1. **Research.** Write `docs/research-2026-12-07-input-events.md`. Use refx (`ref_peers` with the input
   area) to see how two or three peers handle wheel modifiers, key up after a focus or window change, and
   global or window key handlers with layers. Cite file:line, and record where each peer breaks.
2. **Red tests first.** For each failure class in docs/failure-classes.md that this touches (re-entry,
   disposal mid-flight, a handler that panics, a late event after unmount), write the test and show it
   red before writing the code.
3. **Generator.** Extend the dispatch-area seeded generator with modifiers, key up, repeat and window
   handlers, and judge each step against the referee.
4. **Testing.** Filter to your tests only, plain and with `GUI_COLD_CHECK=1`. No full suites. Run
   `tools/check.sh <claimed paths>` before handing back.
5. **API.** Update `docs/api/gui.txt` if the public API changes. Keep the measure counts from rising.
6. **Editing.** Edit only with file-edit tools, and only inside the claims. Claimed:
   - `crates/gui/src/{events.rs, element.rs, window.rs, window/, testing.rs, testing/, app.rs, interact.rs, interact/}`
   - Ask the orchestrator for more paths if you need them. No /tmp. No commit.

## Report

Write a short report and add an "r1" section here:
- what changed, per issue;
- red-before evidence;
- test counts in plain and cold mode;
- the check.sh result;
- the consumer follow-ups.
