# Handoff: GUI-FX-STROKE

This is an engine-lane task with a cap of 3 rounds. It covers issues 412, 481, 524 and 336, plus the decoration half of
issue 561.

## Canonical design

The design comes from two places. When this handoff and they disagree, they win.

- **D244** in docs/decisions.tsv.
- **§3d** ("Decoration styles and colour; dashed and dotted borders") of docs/m10/design-2026-12-07-gui-gaps.md.

## Contract (summary of §3d)

### Text decoration

- `ContentStyle` gains `decoration_style: Option<DecorationStyle>` and `decoration_color: Option<Color>`.
  `DecorationStyle` has four variants: `Solid`, `Dotted`, `Dashed` and `Wavy`.
- `TextDecoration` (style.rs) carries both fields.
- When no colour is set, the line uses the colour of the box that declares it.
- Span styles accept the same two fields. This is the decoration half of issue 561.

### Line geometry

Follow Blink's `decoration_line_painter.cc` (references/chromium):

- **Dotted and dashed** use the stroke-dash rule at `:84` and `:398-480`.
- **Wavy** uses `WavyParams` and `WavyGeometry` at `:220-300`. It is a repeated cubic tile, and its phase is locked
  to the start of the line so the wave does not crawl while text is edited.

### Drawing

- Each line is a `figure::Path`, dashed with the existing `Path::dashed` (figure.rs) and stroked through the path
  pipeline (ADR-0031).
- A solid line stays on the current rect fast path.

### Borders

- `BoxStyle` gains `border_style: BorderStyle`, with variants `Solid`, `Dashed` and `Dotted`. There is one style per
  box. Per-side styles are out of scope.
- Follow Blink's `DrawDashedOrDottedBoxSide` and `EnforceDotsAtEndpoints` in `box_border_painter.cc` (`:401` and
  `:561`):
  - a dash is 3w long, and the gap is fitted so each side ends on a dash;
  - a dot has diameter w;
  - corners are one dashed path along the rounded perimeter.
- The chunk caches the border path by box size, so a steady frame does no work.

### Out of scope

The callers live in chatcn: drop-zone, low-confidence, retrieved-chunks, prompt-template and the guardrail log. After
the engine lands, file one CHATCN issue that lists them. Do not edit chatcn.

## Process (engine lane)

1. **Peer note.** Write `docs/research-2026-12-07-gui-fx-stroke.md` with file:line citations from Blink.
   - Cover the failure modes: crawling waves, a dash phase at a corner, a zero or sub-pixel width, a huge box, a
     non-finite width, high DPI and fractional scale.
2. **Red tests.** Before writing the code, write tests for each failure class this touches and show they fail.
   - Pixel referees should compare against an independent analytic dash or wave model.
3. **Generator.** Extend the seeded retained-frame or paint generator with decoration and border style edits, so that
   each step matches a cold rebuild.
4. **Cost.**
   - A page with only solid lines and borders pays nothing new.
   - Changing a style redraws only that node's chunk.
   - Show the counts.
5. **Commands.**
   - Prefix cargo with `SHADCN_RS_AGENT=GUI-FX-STROKE`.
   - Run only filtered tests, both plain and with `GUI_COLD_CHECK=1`.
   - Regenerate the API snapshot with the tools/check.sh step.
   - Run verdict only on the demos that use border-dashed, if there are any.
   - Run `tools/check.sh <your paths>`.
6. **Report.** Append an r1 section to this file with every changed file, the red-before evidence and the numbers.
   Reply briefly. Do not commit.

## Rules

- Edit only with Edit or Write. Stay inside the claimed paths.
- File out-of-scope findings with `python3 .claude/guard/guard.py issue`.
- Keep the tree compiling for other agents at all times.
- Write nothing to /tmp.

## r1 engineering report

- D244 decoration style and colour resolve at the declaring box or span. An
  unset colour resolves to that box's text colour. Solid lines keep the rectangle
  buffer. Patterned lines use the figure path rasterizer, with the wave anchored
  to the start of the decorated line or span across ink cuts.
- Patterned borders record into the retained node display list. Straight sides
  fit gaps between endpoint marks. Uniform rounded borders fit one closed
  contour, with the seam in a gap. Changing the border pattern leaves the
  layout key unchanged. Negative and non-finite widths on patterned sides
  resolve to zero. The pathological-geometry budget caps the number of fitted
  gaps at 8,192 per path and wave tiles at 8,192 per fragment.
- The peer note is [research-2026-12-07-gui-fx-stroke.md](../research-2026-12-07-gui-fx-stroke.md).
  It records Blink's geometry and snapping rules and WebRender's treatment of
  the repeating tile.

| Failure class | Coverage and red evidence |
| --- | --- |
| 5 and 9 | Change a live rounded border to NaN and infinity. Probe that both paint no border. Zero, negative and 0.125px widths also exercise the geometry directly. |
| 6 and 9 | Seeded span edits exercise repeated setters and a `provide_content` write, a declaring box's colour, and changes to the decoration chain after mount. Before the border recorder was wired, the retained-frame test failed at x=8 on the first 1× dash gap. |
| 11 and 28 | Independent pixel probes use the analytic dash intervals, a rounded corner's quarter-circle length, and cubic Bernstein samples. Before fixing `Path::dashed`, the first round dot failed at (2, 8). The wave referee also renders a deliberately restarted phase and requires a difference over 128/255, while allowing at most 16/255 for the edge tessellation of a cut cubic. Extending the line preserves its overlapping pixels exactly. |
| 13 | A 10,000,000px box with a 0.125px border records a bounded, finite path. The seeded retained-frame scenario checks every step against a cold frame. |

| Scale | Effective edits over 17 steps | Chunks recorded | Chunks encoded | Solid path entries | Idle records, encodes and damaged pixels |
| --- | ---: | ---: | ---: | ---: | --- |
| 1× | 10 | 10 | 10 | 0 | 0, 0, 0 |
| 1.5× | 10 | 10 | 10 | 0 | 0, 0, 0 |
| 2× | 10 | 10 | 10 | 0 | 0, 0, 0 |

Each effective edit recorded and encoded one chunk. No edit changed a box's
size or reshaped text in this scenario.

Changed files under `crates/gui/src/` are `element.rs`, `figure.rs`, `gpu/tests.rs`,
`layout/boxstyle.rs`, `layout/frame.rs`, `layout/mod.rs`, `layout/patch.rs`,
`layout/place.rs`, `lib.rs`, `paint.rs`, `style.rs`, `styled.rs`, `text/mod.rs`,
`text/tests.rs`, and `value.rs`. Documentation changes are `docs/api/gui.txt`,
the research note, this handoff, and the guard's entry in `docs/issues.tsv`.

CHATCN follow-up **682** covers drop-zone, low-confidence, retrieved-chunks,
prompt-template, and the guardrail log, with span setters where needed.

All six `fx_stroke` tests passed plain and with `GUI_COLD_CHECK=1`.
GUI Clippy with all targets and `-D warnings` passed.

The first scoped `tools/check.sh` found a gallery build failure and a
compile-fail doctest mismatch in the shared Select migration. The follow-up ran
all eight gallery motion tests and ten shadcn compile-fail doctests successfully,
verifying the fixes for SELECT-WINDOW **683**. All API snapshots passed in that
run, including the regenerated GUI snapshot. The native gallery has no demo
using `border-dashed`. The headless GPU probes exercise the new patterns.

The follow-up scoped check stalled at the primitives doctest step. Sampling
showed Cargo waiting in a filesystem open during rustc-info lookup. A
standalone retry with the rustc-info cache disabled also stalled, filed as
TOOLCHAIN **684**. The first check had passed all eight primitives doctests
and reached the scoreboard. The pinned formatter passed on the final files.

## r2 brief (orchestrator, merged review)

The canonical design is still D244 §3d. Codex returned FAIL and Claude returned FAIL. Both reviewers reproduced
every finding below plain and with `GUI_COLD_CHECK=1`.

1. **IMPORTANT. A dotted border with unequal side widths paints outside its box.**
   - Repro: a 40×40 box with a 12 px dotted top and 2 px for the other sides puts 88 dark pixels outside the
     box at 1× and 352 at 2×.
   - Cause: the end dots are centred on the inset of the adjacent side (paint.rs:3050-3062), so a 6 px cap spills
     outside.
   - Rule: every mark lies inside the border box. Clamp each end centre at least w/2 from the outer edge, or fit
     the side's length to its own width. Do not clip.
2. **IMPORTANT. A box-declared dashed or dotted line restarts at span boundaries.**
   - Repro: splitting a paragraph into visually identical spans changes 156 pixels. Each span group refits its
     dash (text/mod.rs:2796, :3916).
   - Rule: a decoration declared by the box is fitted once per line, from the first ink to the last ink of that
     line. This is the same anchor the wave already uses, `line_start`.
   - A span that declares its own decoration is fitted over its own run on that line.
   - Identical markup splits must render byte-identically.
3. **IMPORTANT. The negative-width rule depends on the style.**
   - Repro: switching a `-3` border from solid to dashed causes 2 layout cache misses and moves a sibling from
     y=4 to y=10. `used_border_widths` (style.rs:2442) zeroes the width only for patterned sides.
   - Rule: one width-normalization rule for every style. Negative and non-finite widths become 0, so changing the
     pattern never changes layout. Check what solid did with negative widths before this task, and keep the layout
     key independent of the pattern.
4. **IMPORTANT. Rounded and squircle borders with unequal widths render pixel-identically.** The unequal-width
   branch uses a circular contour (paint.rs:3048).
   - Rule: the patterned border follows the same outer and inner shape as the solid border of that box, including
     squircle corners.
   - For unequal widths, take the dash path along the centreline between the outer and inner shapes, which is the
     same contour solid uses.

Two NITs are optional and cheap only:
- Dashed and dotted decorations snap in logical pixels, while solid lines snap in device pixels. Snap all styles in
  device pixels.
- Thin, non-round dotted lines are not fitted to the line ends.

Process:
- Write red tests for findings 1-4 first, from the reviewers' scenarios.
- Add unequal widths, squircle corners, span splits and style flips with a negative width to the seeded generator.
- Keep the zero-redraw idle counts and the one-chunk-per-edit counts.
- Use `SHADCN_RS_AGENT=GUI-FX-STROKE`. Run filtered tests plain and with `GUI_COLD_CHECK=1`.
- Run `tools/check.sh <paths>`.
- Append an "r2 engineering report" below. Do not commit.

## r2 engineering report

All four regressions were observed before the fixes. With the cold checker
enabled, the unequal dotted border coloured 108 pixels outside the box at
1×, including antialiasing. Splitting identical text changed 224 pixels.
Switching a negative border from solid to dashed caused two layout cache
misses. Changing an unequal dashed border from circular to squircle
corners left the corner pixels unchanged.

- Border layout and paint now consume the same used widths for all styles.
  Before round one, solid borders passed raw widths into the layout
  adapter and negative widths could shrink the occupied space. The shared
  used-width rule maps negative and non-finite values to zero. The layout
  key still excludes the pattern.
- Square dotted sides fit endpoint centres with room for their own radius.
  Rounded centreline segments are shortened where needed before fitting
  dots. For unequal widths the rounded centreline averages the solid
  band's outer and inner contours, including the solid band's used corner
  radii. Superellipse sides use the same sampling as figure fills.
- A box fits each dashed or dotted decoration once per line. Adjacent spans
  share the stroke and underline skip-ink pass, and visible fragments keep
  the full pattern's phase. A span's own declarations fit over its run.
  Dashed and dotted strokes snap in device pixels, and thin dotted strokes
  fit their gaps between endpoint marks. Solid rectangles and wavy
  geometry retain their previous raster paths.

Round-two files under `crates/gui/src/` are `figure.rs`, `gpu/tests.rs`,
`paint.rs`, `style.rs`, `text/mod.rs` and `text/tests.rs`. This handoff
records the verification.

All ten `fx_stroke` tests passed plain and with `GUI_COLD_CHECK=1`.
The generator included unequal widths, round and squircle corners, style
flips with a negative side, and seeded equivalent span splits around
descenders. Splits with the same shaping produced byte-identical captures.
The dotted containment test covers square, round and squircle corners at
1× and 2×.

| Scale | Style, width and shape edits | Span edits | Chunks recorded | Chunks encoded | Idle records, encodes and damaged pixels |
| --- | ---: | ---: | ---: | ---: | --- |
| 1× | 16 | 9 | 25 | 25 | 0, 0, 0 |
| 1.5× | 16 | 9 | 25 | 25 | 0, 0, 0 |
| 2× | 16 | 9 | 25 | 25 | 0, 0, 0 |

Solid scenes had zero path-cache entries. The style flips with a negative
side and the corner-shape edits had zero layout cache misses.

The scoped `tools/check.sh` passed the eight gallery motion tests, the API
snapshots and fixtures, both doctest steps, formatting, and the scoreboard
ratchets. The workspace compile reported 49 errors in concurrent CHATCN
batch edits, recorded through the guard as issue **691**. The scoped run
also flagged a corner sample count addition. After using saturating
addition, GUI Clippy passed with all targets and `-D warnings`.
