# PLOT-HOVER round 2: verify only (engine lane)

This round checks fixes. Do not hunt for new problems.

Read these first:
- `docs/m10/plot-hover-architect.md` (D149);
- `docs/m10/plot-hover-r2-brief.md`;
- the "Round 2" section of `docs/m10/plot-hover-r1-report.md`;
- the round 1 reviews, `plot-hover-r1-codex.md` and `plot-hover-r1-claude.md`.

## Check

1. **The five round-1 repros.** Mark each FIXED or NOT FIXED, with the observed values:
   - Codex: overlay, sibling stale, double leave, scroll with two plots;
   - Claude: the ancestor clip.

   Under D149, the "sibling stale" finding is resolved by the rule. A sibling bound to `on_hover` paints one frame after the change shows, never wrong, and converges with no motion. Check that it holds that bound. Rebuild the repros from the descriptions in the reviews.
2. **D149 conformance.**
   - A resting pointer goes through one path only: `hover_at` → `locate` → `Shown::hit`. `settle_drawing_hover` is gone, and nothing hover-related runs in the layout loop.
   - One hover state holds both the boundary chain and the drawing hover.
   - The plot is queried only when the window hit test returns the plot. The query uses the shown box and the picture the shown frame painted.
   - Each result change is delivered once. A leave is delivered once.
3. **Class 26 and the generator.**
   - Class 26 is in `docs/failure-classes.md`.
   - The generator covers overlay, clip, scrolling two plots, modal, inert and hidden, leave and re-enter, replace, and a lagging shown frame.
   - The report says 4 broken variants fail it. Check that claim by reading; don't edit source.
4. **Cost.** No hit query in a steady frame. Over a non-drawing, one content-kind check only. Ordinary nodes keep their size.

## Rules

- Read-only.
- Codex names its file `crates/gui/tests/poc_<tag>.rs`; Claude names it `repro_<tag>.rs`. Delete it before you reply.
- Run each check plain and with `GUI_COLD_CHECK=1`:
  - `--test plot_marks`;
  - `--lib chunk`;
  - `--test shown_frames`;
  - `boxes_moving_under_a_resting_pointer`;
  - `cargo test -p shadcn --test content_measure -- --ignored`.
- Verdict: PASS, or FAIL with the item that is NOT FIXED, its code path and the repro that was run.
- Raise a new IMPORTANT finding only if round 2 caused it, and only with a repro that was run.
