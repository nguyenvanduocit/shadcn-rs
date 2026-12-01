# PLOT-HOVER round 1 · Claude review · FAIL

The orchestrator saved this from the reviewer's returned text. An earlier attempt died on an API error. The reviewer deleted its own repro and the dead attempt's repros.

## Root cause behind Codex's four findings (architectural)

`settle_drawing_hover` (`interact.rs:2165`) is a second resting-pointer path. The existing one is rehover/converge → `hover_at` → `Shown::hit`, and it also owns boundary hover. The new path differs from it in three ways:
- it looks the remembered plot up by id (`:2172`) and runs no window hit test;
- it maps the pointer through laid coordinates (`Shown::new(frame, None, ..)`, `:2176`), not the presented frame;
- it keeps its own state (`drawing_hover.result`), which the boundary leave in `with_plot_hover` (`element.rs:632`) never reads.

Each Codex finding follows from one of these:

| Codex finding | Cause |
|---|---|
| #1 overlay | no hit test, so an occluding element is ignored |
| #2 stale sibling | a plot that newly comes under the pointer is found only by converge after paint |
| #3 double leave | both paths deliver the leave |
| #4 scroll | laid and presented coordinates differ |

**Fix direction.** One hit test and one state for the resting pointer, shared by boundary hover and plot hover. This is the architect's call. Which frame the hit judges is open: the one about to be painted, or the one presented.

## IMPORTANT: an ancestor clip is ignored, so a clipped-away bar is reported

**Code path.**
1. `settle` (`interact.rs:3640`) calls `settle_drawing_hover`.
2. `update_drawing_hover` (`:2108`) queries the plot (`:2148`).
3. `PlotPicture::hit` checks only the plot's own content box (`plot.rs:868`), so an ancestor's clip is never applied.

**Repro.** A 100 px plot sits in a 100 px wide container with `overflow(Hidden)`, whose height is bound to a signal. The pointer hovers at (80.5, 60.5) over empty space. In one frame, the container shrinks to 40 px and `points.push(3, 0.75)` adds a bar under the pointer.

| Step | Handler calls | Pixel at the pointer |
|---|---|---|
| after hover | `[None]` | |
| first frame | `[None, Some(1), None]` | white `[255, 255, 255, 255]` |
| settled | `[None, Some(1), None]` | |

The run panicked: a hit was reported for a bar clipped away at the pointer. The output was the same plain and with `GUI_COLD_CHECK=1`.

**Wider risk.** The re-hit bypasses every hit-test rule. The modal floor, inert nodes and hidden nodes are probably bypassed too; this was not reproduced.

**Generator.** It should gain a clip or scroller-shrink step. Its probe never leaves the plot, which is why it misses these cases.

## NITs

- **Layout pass cap.** The loop (`app.rs:1657`, 4 passes) does not settle after the last pass. Converge corrects that after paint, so the error is bounded.
- **Feedback handler.** A handler that moves its own bar fires about 3 callbacks per frame and keeps frames coming. This is wrong app code, and the bound holds.

## Sound

- **Cost.** A steady frame returns early on the `(epoch, end, scale)` key. A pointer that is not over a plot returns at once.
- **Memory.** An ordinary node's hover slot is still 16 bytes.
- **Classes 1, 3 and 19.** Calls go through the owner gate, the result is recorded before user code runs, and removal clears the state.
- **Referee.** It is independent of the live re-hit path.
- **`boxes_moving_under_a_resting_pointer`.** It passes.

## Runs

All plain and with `GUI_COLD_CHECK=1`:
- `plot_marks`: 11
- `--lib chunk`: 38
- `boxes_moving...`: 1
- `content_measure`: 9, plus 2 `--ignored`
