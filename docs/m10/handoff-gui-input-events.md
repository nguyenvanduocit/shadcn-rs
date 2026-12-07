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

## r1

- **562/585.** `WheelEvent` supplies held modifiers alongside its existing
  pointer position. Consuming a modified wheel leaves the scroll offset
  alone. An ordinary wheel can still reach the scroller. D243 excludes
  native pinch and Shift-wheel mapping.
- **570.** `KeyEvent.repeat` carries auto-repeat. `Div::on_key_up` follows the
  current focused path and then the layer floor, without press defaults.
  Blur releases held keys in press order before pointer cancellation.
  The winit adapter pairs each native key and device with its press-time
  logical key before logging. The adapter clears its table on blur. The
  public event and v3 `keyup` record carry logical keys.
- **590.** `Scenario::click_with` and `wheel_with` dispatch modifier changes
  around the gesture and restore the previous modifiers. `key_up` and
  `hold` use normal dispatch and `press` accepts modifiers.
- **591.** The existing `Div::on_window_key` walks only its frame's indexed
  listeners in paint order. The modal floor and node lifetime still apply.
  The cost test visits one listener with either 0 or 512 ordinary nodes.

The four pre-feature tests failed in the expected places for re-entry,
mid-dispatch disposal, late release after Blur, and panic during a Blur
flush. Before native pairing, replay of Shift+A down, Shift up, a up
released Shift only. It now also releases A. The research note is
[input-events](../research-2026-12-07-input-events.md).

The three `scroll.rs` test literals (Home, ArrowDown and End) gained only
`repeat: false`. They were at lines 1170, 1463 and 1521 when edited.
The regenerated GUI API snapshot also records GUI-FX signatures from the
shared checkout.

Eighteen focused tests passed in each mode, plain and with
`GUI_COLD_CHECK=1`. They cover nine unit tests, the seeded keyboard model,
two repeat regressions, and six dispatch and ownership checks. The model
compared handler output with its independent press-order model for 48
steps per seed across four seeds. The broader dispatch panic sweep passed
in plain mode. Its cold run was interrupted after nine minutes once the
focused verification and scoped `tools/check.sh` had passed.

Consumer follow-ups

- `knowledge/embedding_map` uses the pointer anchor for zoom and retains
  the points layer on pan.
- `computer_use/sensitive_action_gate` uses key down, repeat and key up for
  the Space/Enter hold.
- `span-annotator` exercises Shift-click to extend selection.
- `pairwise-vote` adopts `on_window_key` for unfocused keys 1–4.

## r2

- `Scenario::hold` releases the key and restores modifiers before propagating
  a panic. A panic from the release handler preserves the original repeat
  panic. `press` restores modifiers on unwind. The audit also verified
  modifier restoration for panicking `click_with` and `wheel_with` handlers.
- The log writer and standalone recorder emit v3. The parser accepts v2 and
  v3. The v3 encoding distinguishes a standalone log from explicitly empty
  field metadata.
- The UI bubbles wheel handlers past nested scrollers before applying default
  scroll. Paint propagates the ancestor-handler flag across scroll containers,
  so the compositor can dispatch a handler-free wheel directly from its
  existing hit and scroller tables.

Before the fixes, the hold delivered zero releases before unwinding,
`press` leaked Shift into the next input, the key-up log advertised v2,
and a Ctrl+wheel moved the nested scroller by 30 px. The handler-free
compositor test was green on the baseline. The keyboard model now generates
panicking holds, and the wheel model checks offset and delivered modifiers
after every generated step on both routes.

Twenty filtered tests passed plain and twenty passed with
`GUI_COLD_CHECK=1`. The log property checked 5,000 generated round trips
in each run. Scoped `tools/check.sh` passed.

Shared GUI-FX hunks at edit time

- `crates/gui/src/compositor/mod.rs` line 124 and lines 2188–2193 document
  and check the ancestor flag before default scroll.
- `crates/gui/src/paint.rs` lines 1878–1879, 1895–1898, and 1914 document,
  compute, and store the propagated flag.
