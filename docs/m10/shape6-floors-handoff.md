# SHAPE6-FLOORS handoff (issue 467, port lane, cap 2)

## Goal
Issue 467 lists 11 demos that scored below their per-demo verdict floor (`crates/shadcn/verdict/baseline/<style>.tsv`)
in a run on 2026-12-04.

The users who gain: an app using these components in these styles should match shadcn React. The reference is
React, or the Vue fallback (D185) for demos with no React version. All 11 here are `.vue` fallbacks.

| Style | Demos | Committed floor |
|---|---|---|
| maia | input-otp InputOTPFormDemo: native 450×355 vs reference 370×355, score 0 | 95.2 |
| vega | code-block CodeBlockAnsiDemo | 97.7 |
| vega | number-field NumberFieldDisabledDemo | 98.4 |
| vega | questionnaire QuestionnaireControlledDemo, QuestionnaireProgressDemo, QuestionnaireSkipDemo | 100 |
| maia | questionnaire QuestionnaireControlledDemo, QuestionnaireProgressDemo, QuestionnaireSkipDemo | 100 |
| lyra | code-block CodeBlockHeightDemo | 100 |
| lyra | code-block CodeBlockHighlightingDemo | 100 |

The issue's evidence is in `docs/m10/sty-shape-6-brief.md` and `target/sty-shape-6-verdict/control-{vega,maia,lyra}`.
Many commits have landed since (the text line-break fix 81d6f3e0, the layout fixes), so some misses may already be
gone.

## Steps
1. **Re-measure at HEAD.** Run verdict only on these pages and styles:
   - `crates/shadcn/verdict/run.sh --style vega code-block number-field questionnaire`
   - `--style maia input-otp questionnaire`
   - `--style lyra code-block`

   Record the score and floor of every demo above in this file. A demo that now meets its floor needs no further
   work.
2. **Find the cause of each remaining miss** on the side-by-side and diff images. Look at the component's width,
   text, spacing and tokens against the reference markup. For example, InputOTPFormDemo is 80 px wider than React:
   find which part is wider.
3. **Fix it in the component** (`crates/shadcn/src/{input_otp,questionnaire,code_block,number_field}.rs`, or the
   demo in `crates/shadcn/examples/docs/`).
   - Port the value, not the CSS mechanics.
   - A miss that needs a gui engine change stops there: file it with `guard.py issue`, owner set to the engine area.
     Do not patch gui.
4. **Floors.** Raise a demo's floor in `baseline/<style>.tsv` to its new score when a fix lifts it. Never lower a
   floor. A deliberate difference from the reference goes in `verdict/better.tsv` with its reason.
5. **Tests.**
   - Add a scenario test for any behaviour you change, and run it plain and with `GUI_COLD_CHECK=1`.
   - Run only the tests you touch.
   - Finish with `tools/check.sh <your paths>`.

## Rules
- Port lane (D112): one Codex review for IMPORTANT findings only, cap 2. `tools/score.py` must not get worse.
- Edit only with Edit/Write: no heredocs or sed into source.
- Prefix cargo with `SHADCN_RS_AGENT=SHAPE6-FLOORS`.
- No git writes; the orchestrator requests the merge.
- Do not touch FIELD-DELTA-MEASURE's paths: `crates/gui-telemetry`, `crates/gui/src/profile*`, `crates/gui/src/app.rs`
  and `crates/gui/src/layout/{engine/attr.rs, engine/mod.rs, write.rs}`.

## Results
(engineer appends here)

### r1 (2026-12-12, HEAD 7a80ddd4 + this change)
All 11 references are now React examples (`react/demos.tsv` maps every `.vue` name to an apps/v4 `.tsx`).
Runs: `run.sh --style vega code-block number-field questionnaire`, `--style maia input-otp questionnaire`, then
`--style <each of the 8> code-block` after the fix.

| Style | Demo | Floor | HEAD | After | Cause | Disposition |
|---|---|---|---|---|---|---|
| maia | InputOTPFormDemo | 95.2 | 98.1 | 98.1 | 370x355 on both sides now (fixed by earlier commits) | floor raised to 98.1 |
| vega | CodeBlockAnsiDemo | 97.7 | 97.6 | 99.9 | title text 3.5 css px right of React's: the port put a space before an icon title (Vue-era markup); React's JSX drops the line break, so the icon's `me-1.5` is the only gap | fixed in `code_block_title`; floor raised |
| vega | NumberFieldDisabledDemo | 98.4 | 98.3 | 98.3 | value digits 1-2 device px higher than Chrome (rows 78-99 vs 80-100); same in NumberFieldDemo | engine, existing #187 (text in fixed-height inputs) |
| vega, maia | QuestionnaireControlled / Progress / Skip | 100 | 99.9 / 99.8 / 99.9 | same | layout equals Chrome (choices 49.25 px, 12 px gap); the middle choice's edges and label sit one device px off: ours rounds device-px positions (0/99, 123/221, 245/344), the reference shows css-px rounding (0/98, 122/222, 246/344) | engine, new #1026 (+ #378 for the text baseline) |
| lyra | CodeBlockHeightDemo / HighlightingDemo | 100 | 99.4 / 99.2 | same | one code line's glyphs one device px off (22.75 px leading): text baseline rounding | engine, existing #378 |

The fix lifts every code-block demo with an icon title, in every style (floor -> new score, all raised):
Header vega/maia/sera 96.0, nova 95.9, lyra 97.2, mira 96.8, luma 90.7, rhea 99.6 -> 99.0/99.0/99.0/98.6/99.9/99.9;
Size -> 99.4 (vega, lyra, maia, nova, sera), 99.0 mira, 100.0 luma and rhea; CodeBlockDemo -> 99.7 (vega, lyra, maia,
nova, sera), 99.6 mira, 99.9 luma and rhea; Actions (was 93.1-97.9 outside rhea) -> 99.3, mira 98.9, luma and rhea 99.9;
Ansi -> 99.9, mira 99.6, luma and rhea 100.0. Luma CodeBlockRTLDemo 95.2 -> 99.7 (raised).

New miss from the fix: CodeBlockRTLDemo 97.1 -> 96.0 (vega, maia, nova, sera), 98.0 -> 97.1 lyra, 97.4 -> 96.5
mira, 99.8 -> 99.7 rhea. The title's start edge now matches Chrome exactly (device x 832 on both sides); the old
space shifted our narrower Arabic title over Chrome's wider one. Chrome draws the w500 Arabic fallback much heavier
(79 px wide, ink 165k) than ours (67 px, 106k), while the w400 paragraph matches within 1%: engine, new #1025.
Floors kept (not lowered).

Unchanged and not in scope: lyra CodeBlockMarkdownDemo scores 0 against a 0.0 floor (448x467 vs 448x455).

Test: `code_block::surface_tests::an_icon_title_starts_its_text_at_the_icons_end_margin` (red on the old title:
`TextNotFound("Terminal")`), plain and cold green; `--lib code_block` 9/9 plain and cold.
