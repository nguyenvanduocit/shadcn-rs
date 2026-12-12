# RATIO r1 Claude review

**Verdict: FAIL.** Two IMPORTANT findings, both on Chrome correctness.

## What held

- **Referee:** the referee is real Chrome. A re-capture of `engine/ratio_matrix` is byte-identical.
- **Pass bound and cold rebuild:** both held in about 110 cases.
- **Cost:** unchanged at 170,007 layout misses and 60,000 leaf measures.

## IMPORTANT 1: a ratio box whose inline size comes from its content keeps its content height (class 58)

This happens when the container is shrink-to-fit:

- a flex column with `align-items:flex-start`;
- a grid with `justify-items:start`;
- an absolute box with auto width.

In each case the ratio never gives the box a height.

- `ratio.rs:274-275`: `geometry()` builds `known` from the imposed size, the fixed limits and the styled size. None of
  these is set here.
- `ratio.rs:303-312`: `Ratio::find` returns `None` when no axis is known before content, so `with_ratio` never runs.
- `leaf.rs:250-261` already has the missing rule for leaves: transfer from the width the box took. Only `InherentSize`
  uses it, and block, flex and grid have no equivalent. One rule living in only one context is class 58 itself.
- The matrix never has an inline size that comes from content, so it cannot catch this.
- **Root cause:** `Ratio::find` should also transfer once the inline size has been resolved from content, as Blink's
  `may_apply_aspect_ratio` does (`inline_size != kIndefiniteSize`, `length_utils.cc:829`).

| Case | Chrome 145 | Engine |
|---|---|---|
| column flex-start, `aspect-ratio:2`, child 100x10 | 100x50 | 100x10 |
| grid `justify-items:start`, same box | 100x50 | 100x10 |
| absolute `left:0;top:0;aspect-ratio:2`, block or flex inside | 100x50 | 100x10 |
| grid start, `<p>Hello world</p>` as a leaf | 84.5x42.25 | 84.48x42.24 (matches) |
| grid start, the same text inside a div | 84.5x42.25 | 84.48x24 |
| column flex-start, `<p style="aspect-ratio:2">` | 84.5x42.25 | 48x24 |
| root `width:fit-content;aspect-ratio:2` | 100x50 | 800x400 |

## IMPORTANT 2: percentage limits are no longer transferred for absolute boxes and Taffy-path grid items (probable regression)

- `ratio.rs:432-461`: `Untransferred::limits` transfers only px limits; `definite` at :439-440 accepts only `Length`.
  `Untransferred` also hides `aspect_ratio()` from Taffy.
- Before this change, Taffy 0.15.1 resolved percentage limits against the containing area and then transferred them
  (`oof.rs:504-520`, `grid_item.rs:350-363`).
- **Root cause:** the style adapter has no containing-block size, so it cannot transfer a percentage limit.

| Case | Chrome 145 | Engine |
|---|---|---|
| grid rows `100px`, item `aspect-ratio:2;max-height:20%` | 40x20 | 400x20 |
| the same with `max-height:20px` (control) | 40x20 | 40x20 (matches) |
| absolute `left:0;right:0`, `max-height:20%` | 40x20 | 400x20 |
| absolute `left:0;top:0`, `min-height:30%` | 60x30 | 0x30 |

## Repro

- **File:** `crates/gui/tests/repro_ratio_claude.rs`, now deleted.
- **Command:** `SHADCN_RS_AGENT=RATIO cargo test -p gui --test repro_ratio_claude`, run plain and with
  `GUI_COLD_CHECK=1`. Both gave the same result: 9 cases differ from Chrome. The two controls match.
- **Chrome:** Chromium 145.0.7632.109, with the `layout.mjs` reset and Inter 16px/24px.

## NIT

- **Generator not extended.** The generator gets no new ratio edits: it never sets `min-height:0` or percentage limits
  on a ratio box. `class58_ratio_minimum_edits` covers one fixed tree only.
- **Broken-variant gate.** The provisional-placement variant now needs `expose_provisional_placement` before the gate
  can see it.

## File as issue (owner RATIO)

- **Stretched flex item with auto width and `max-height`.** Chrome gives 100x20, the engine 40x20. The engine clamps
  the automatic minimum by the transferred max (`flex.rs:1116-1118`). css-flexbox §4.5 sides with the engine. Decide
  between matching Chrome and adding a `better.tsv` row.
- **Holes in the check.sh scan (class 14).** The scan misses:
  - `.and_then(CoreStyle::aspect_ratio)`;
  - `w * self.ratio`;
  - a renamed ratio scalar;
  - image natural-ratio arithmetic in `layout/leaf.rs`, which is outside the scanned directory.

**FAIL**
