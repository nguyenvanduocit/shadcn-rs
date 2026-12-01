# PLOT-HOVER round 2: fix brief (orchestrator, 2026-12-01, engine lane, cap 3)

Round 1 failed with 5 IMPORTANT findings:
- Codex (`docs/m10/plot-hover-r1-codex.md`): overlay, a sibling one frame stale, a double leave, scroll.
- Claude (`docs/m10/plot-hover-r1-claude.md`): an ancestor clip, plus the root cause behind all five.

The root cause is a second resting-pointer path. The architect redesigned it: **D149**, `docs/m10/plot-hover-architect.md`. Read the design note first and implement it as written.

## In short

- **One path.** A resting pointer is judged only by `hover_at` → `locate` → `Shown::hit`, through the existing converge. That happens once per pointer and per shown frame. Nothing hover-related runs in the layout loop.
- **One state.** The hover state holds both the boundary chain and the hovered drawing's `Option<Hover>`. One `commit_hover` writes both.
- **The frame judged is the one shown.** A sibling bound to `on_hover` paints one frame after the change is shown, like node hover styles. D149 drops the "same frame" requirement, so Codex finding 2 is resolved by the rule, not by code.
- **The plot query runs only when the window hit test returns the plot itself.** It uses the plot's own coordinates and its shown box. It reads the picture the shown frame painted, from a small table on `Presented`, shared the way `ShownTexts` is. The anchor maps back through the same mapping.
- **The handler is called only when the value changes,** starting from `None`. `with_plot_hover` ignores boundary events, so a leave is delivered once.

## Delete from round 1

- `settle_drawing_hover` and its call in `settle`;
- `HoveredDrawing.seen`;
- drawing hover's use of laid boxes and coordinates;
- the `Boundary(false)` arm;
- the "first frame" swatch assertions.

Keep the plot hit query, the geometry shared with paint, the owner gate, and the `content_measure` regressions.

## Tests

- Add failure class 26, "a second path to one judgement", to `docs/failure-classes.md` with the text from the design note.
- Add tests for classes 1, 2, 3/19, 8, 11, 13 and 26, covering all 5 review repros: overlay, clip, scroll with two plots, leave once, and stale-sibling-then-correct-next-frame.
- **Generator steps:**
  - resize across the pointer;
  - append, and append then narrow;
  - overlay;
  - ancestor clip;
  - scrolling two plots;
  - modal, inert and hidden;
  - leave and re-enter;
  - replace;
  - a handler that writes to its own plot;
  - one seed with the shown frame lagging the commit.
- **Referee:**
  - a fresh mount hovered by a real pointer move;
  - a check that the log has no repeats;
  - a swatch one frame after the change is shown.

  Show that it catches 4 broken variants: re-hit by id, a laid anchor, a double leave, and no re-check when the picture changes.

## Claims

Your claims stand:
- `chunk`, `interact.rs`, `events.rs`, `element.rs`;
- `tests/plot_marks.rs`, `shadcn/tests/content_measure.rs`.

If the `Presented` table needs another gui file, such as `compositor/`, `app.rs` or `frame.rs`, ask once and list every path you need.

## Run

Each plain and with `GUI_COLD_CHECK=1`:
- the `plot_marks` test target;
- the `chunk` lib tests;
- `boxes_moving_under_a_resting_pointer`;
- `content_measure -- --ignored`.

Also run gui clippy and rustfmt on your files, and `score.py --measure`.

Write a "Round 2" section in `docs/m10/plot-hover-r1-report.md`. Don't commit.
