# Handoff: VERDICT-FORMS

This is a side-lane task that follows the port-lane rules: one Codex review, a cap of 2 rounds, and engine changes
filed rather than patched. It covers issues 396 and 397; read their full text with
`python3 .claude/guard/guard.py issues VERDICT-FORMS`.

## Canonical rules

- D185: the verdict reference is shadcn React (Radix) in Chrome, in every style.
- AGENTS.md "Port the value of shadcn, not its CSS mechanics."
- Record any deliberate improvement over React in crates/shadcn/verdict/better.tsv.

## Goal

**396.** Bring these demos to at least 99 in every style (Vega, Nova, Maia, Lyra, Mira):
- NativeSelectFormDemo
- StepperForm
- NativeSelectDemo
- NativeSelectGroupsDemo
- NativeSelectInvalidDemo

The scores before this task, all in Mira:

| Demo | Mira score | Known cause |
|---|---|---|
| NativeSelectFormDemo | 56.9 | label, select and submit sit at different heights (116 vs 119 px) |
| StepperForm | 49.9 | ends 9 px high, and its rows move relative to the step headers |
| NativeSelectDemo | 96.9 | chevron and right edge |
| NativeSelectGroupsDemo | 98.4 | |
| NativeSelectInvalidDemo | 94.7 | |

**397.** These intrinsic card widths must match Chrome:

| Demo | Ours | Chrome |
|---|---|---|
| InputOTPFormDemo | fit-content card capped at 448 px | 354 px |
| MessageScrollerAnimationDemo | empty card 386 px | 327 px |

See the CardHeader inline-size containment repro in issue 311. If the fix needs a gui layout contract change
(intrinsic sizing with inline-size containment), stop and file it with guard. Fix only what shadcn or primitives can
fix.

## Process

1. Run verdict on these pages only, in all styles, before you change anything: form, form_stepper, native-select,
   input-otp, message-scroller.
2. Fix the issues, adding a scenario test for each layout change. Each scenario must pass both plain and with
   `GUI_COLD_CHECK=1`.
3. Run verdict on the same pages again after the fix. The score must not drop below the floor.
4. Use `SHADCN_RS_AGENT=VERDICT-FORMS`, then run `tools/check.sh <paths>`.
5. Append an "r1 report" to this file with a before-and-after table per style. Do not commit.

## r1 report

Applied the pinned Vue forms’ snug field-label leading to the Country, stepper text and Drink fields. The native select chevron now uses the design’s default glyph size and keeps the existing right inset and vertical centering.

The light verdict covered `form`, `form_stepper`, `native-select`, `input-otp`, and `message-scroller` at every style’s default theme. Before and after used the same captured references and tolerance.

| Style | NativeSelectFormDemo | StepperForm | NativeSelectDemo | NativeSelectGroupsDemo | NativeSelectInvalidDemo | InputOTPFormDemo | MessageScrollerAnimationDemo |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Vega | 66.2 → 99.9 | 37.4 → 99.9 | 100.0 → 100.0 | 100.0 → 100.0 | 95.9 → 95.9 | 0.0 → 0.0 | 99.6 → 99.6 |
| Nova | 62.9 → 99.8 | 37.0 → 99.2 | 100.0 → 100.0 | 100.0 → 100.0 | 97.0 → 97.0 | 0.0 → 0.0 | 17.2 → 17.2 |
| Maia | 65.3 → 99.9 | 35.8 → 99.9 | 100.0 → 100.0 | 100.0 → 100.0 | 98.1 → 98.1 | 0.0 → 0.0 | 99.5 → 99.5 |
| Lyra | 59.8 → 100.0 | 49.5 → 100.0 | 99.8 → 99.8 | 100.0 → 100.0 | 90.7 → 90.7 | 0.0 → 0.0 | 0.0 → 0.0 |
| Mira | 56.9 → 100.0 | 49.9 → 100.0 | 96.9 → 99.6 | 98.4 → 99.8 | 94.7 → 96.5 | 0.0 → 0.0 | 0.0 → 0.0 |
| Luma | 77.5 → 99.9 | 46.9 → 100.0 | 100.0 → 100.0 | 100.0 → 100.0 | 99.4 → 99.4 | 0.0 → 0.0 | 99.6 → 99.6 |
| Rhea | 75.7 → 99.9 | 46.8 → 100.0 | 100.0 → 100.0 | 100.0 → 100.0 | 99.4 → 99.4 | 0.0 → 0.0 | 99.6 → 99.6 |
| Sera | 82.6 → 100.0 | 62.9 → 100.0 | 97.6 → 100.0 | 99.2 → 100.0 | 95.5 → 99.6 | 0.0 → 0.0 | 99.2 → 99.2 |

- Issue 396 reaches 99 on both forms and both standalone valid-select examples in all eight styles. Invalid selects are still below 99 in Vega, Nova, Maia, Lyra and Mira. Guard #712 tracks the remaining intrinsic width mismatch. Chromium rounds the widest option up to a whole CSS pixel before adding padding, while the native grid uses the fractional text width.
- Issue 397 depends on inline-size containment of the card header. The Mira verdict still measures InputOTPFormDemo at 450 vs 354 px and MessageScrollerAnimationDemo at 386 vs 327 px, including the rings. Guard #711 records the fresh repro against the engine contract in #311.
- All 216 before/after scores held or improved. Three existing committed floor misses also reproduced before the patch: Maia InputOTPFormDemo (0.0 vs 95.2, #711), Vega MessageScrollerPreviousContextDemo (64.4 vs 69.5, #464), and Sera MessageScrollerOpeningPositionDemo (68.7 vs 69.5, #715).

The three `verdict_forms_` scenarios passed both plain and with `GUI_COLD_CHECK=1`. The release docs build and scoped `tools/check.sh` passed, including the workspace check and shadcn Clippy. The independent Codex review found no IMPORTANT issues.

## r2 report

Issue #712 remains blocked on the GUI measurement API. Native select already sizes its grid track from the widest shaped option. It needs the ceiling of that width in logical pixels before the field adds padding and borders. The public measurement callback observes a placed border box after layout. Separate shaping in shadcn would miss the mounted typography inherited from ancestors or supplied by the caller’s class callback.

Guard #716 specifies a layout-only opt-in on option text. It rounds the intrinsic shaped width in the GUI text leaf’s regular and paired min/max measurement paths (`measure_inline` and `measure_pair` in `crates/gui/src/layout/leaf.rs`). The grid’s maximum of rounded widths is the rounded maximum. Definite widths and text rendering keep their existing behavior.

The rerun scored only the `native-select` page, using the pinned Chrome captures from r1. All 40 scores matched r1 and met their committed style baselines. Invalid select remains below the requested 99 in five styles.

| Style | Invalid score r1 → r2 | Rust width (px) | Chrome width (px) |
| --- | ---: | ---: | ---: |
| Vega | 95.9 → 95.9 | 119 | 120 |
| Nova | 97.0 → 97.0 | 119 | 120 |
| Maia | 98.1 → 98.1 | 121 | 122 |
| Lyra | 90.7 → 90.7 | 105 | 106 |
| Mira | 96.5 → 96.5 | 97 | 98 |
| Luma | 99.4 → 99.4 | 121 | 122 |
| Rhea | 99.4 → 99.4 | 119 | 120 |
| Sera | 99.6 → 99.6 | 103 | 104 |

All three `verdict_forms_` scenarios passed plain and with `GUI_COLD_CHECK=1`. The scoped `tools/check.sh` passed.
