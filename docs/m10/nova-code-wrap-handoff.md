# NOVA-CODE-WRAP handoff (issue 314; D185 verdict against shadcn React in Chrome; ADR-0019 text)

## The finding (issue 314, systemic)
Nova code wrapping differs from Chrome at equal content widths:
- CodeBlockTraceDemo: both text boxes 398 px wide. In "Error: listen EADDRINUSE: address already in use :::3000",
  gui ends the line at "in"; Chrome keeps "use" on the line.
- TestResultsDemo: both text boxes 278 px wide. In "  at Object.<anonymous> (src/payment.test.ts:58:22)", gui
  wraps after "(src/"; Chrome wraps before "(src/".
Chrome CODE: font-size 12px, white-space: pre-wrap, word-break: normal, overflow-wrap: break-word; PRE padding 10px,
widths 418 and 298 px. Measured with per-character DOM Range client rects and `docs --style nova --inspect
code-block/test-results`.

## Two likely causes (prove which, do not guess)
1. **Break opportunities.** Chrome uses ICU line breaking (UAX #14) with its own tailoring; whether "/" followed by
   a letter is a break opportunity (LB rules for SY) and how "(" is treated (OP: no break after) decide case 2.
   Compare gui's break iterator (parley / swash / icu_segmenter in crates/gui/src/text) with Chrome's for the exact
   strings. Peers: references/ (look up how Blink's `LazyLineBreakIterator`/`NGLineBreaker` and cosmic-text or
   parley pick breaks; refx `peers "line break" -a text`).
2. **Widths and trailing spaces.** In pre-wrap, Chrome hangs trailing preserved spaces (CSS Text 3 §4.1.3: they do
   not count against the line width); if gui counts the space before "use" (case 1), the line ends early. Also check
   monospace advance widths at 12 px against Chrome's rects (a sub-pixel difference per glyph times 60 glyphs).

## The work (engine lane, text; cap 3)
- A short research note (docs/research-2026-12-11-nova-code-wrap.md) with file:line citations for the rule chosen.
- Red tests first: the two strings at the measured widths give Chrome's breaks (failure class: a second path to one
  judgement if gui measures differently in layout and paint; check `layout/field.rs` agrees with the paint path).
- Fix the rule in crates/gui/src/text (and layout/field.rs if the width or break check lives there).
- verdict on the two demos (crates/shadcn/verdict/run.sh, nova style, code-block and test-results only): not worse,
  ideally better; any deliberate difference goes in better.tsv.

Rules: AGENTS.md; one writer (D340); Edit/Write only; no git writes, no /tmp; filtered tests only; prefix cargo with
SHADCN_RS_AGENT=NOVA-CODE-WRAP; do not touch crates/gui/src/layout/engine/ (L2-COUNTS-A awaits merge there);
`tools/check.sh <your paths>`; report merge paths and a `contract-tests:` line.

## Results
(engineer appends here)

### r1 (2026-12-11)
**Cause: break opportunities (cause 1), not widths.** `TextSystem::shape` built every Parley layout with no
line-break override, so the soft wrap opportunities were ICU's UAX #14 defaults. Chrome uses Blink's own rule:
- it always breaks after a run of spaces, even before ":" (LB13 forbids that), so case 1 keeps "use";
- its ASCII pair table never breaks after "/", so case 2 breaks before "(src/", not after "/".

Trailing spaces already hang (`hanging_advance`), and both lines miss by whole characters, so width is not the
cause. Research: docs/research-2026-12-11-nova-code-wrap.md (Parley's `CHROMIUM_LINE_BREAK_OVERRIDE`, its Chrome
recorded-break test, and rune and gpui-ce, which ship it).

**Fix:** `b.set_line_break_override(Some(parley::CHROMIUM_LINE_BREAK_OVERRIDE))` in the one builder
(crates/gui/src/text/mod.rs, `TextSystem::shape`). Lines, min-content, pretty, balance and clamp all read that one
analysis, so no second path judges breaks (failure class 26). layout/field.rs is not involved.

**Red tests first** (crates/gui/src/text/tests.rs). Each failed on the tree before the fix with gui's old breaks:
- `a_line_may_break_after_spaces_before_a_colon_as_chrome_breaks_it`: was ["…already in ", "use :::3000"].
- `a_line_never_breaks_after_a_slash_before_a_letter_as_chrome_breaks_it`: was ["…<anonymous> (src/", "payment…"].
- `min_content_takes_chromes_break_opportunities_too`: was 158.4, the expected value is 27 characters = 194.5.

Failure classes:

| Class | Test or reason |
|---|---|
| 26, a second path to one judgement | `min_content_takes_chromes_break_opportunities_too`. Layout and paint share one `Shaped` layout. |
| 1–25, 27–46 | Not touched: a pure function of the text, with no reactive, structure, timing, threads or queues. |

**Verification**
- The 3 new tests pass plain and cold.
- The text module tests (`text_engine::`, 193 passed and 3 ignored) pass plain and cold.
- Verdict, nova:
  - code-block: 25/25 judged, none below the baseline. CodeBlockTraceDemo went from 95.3 to 100, and
    CodeBlockActionsDemo from 93.1 to 98.
  - test-results: TestResultsDemo went from 97.3 to 100, and TestResultsSuitesDemo stays at 100.
- Verdict, vega sample (typography, card, alert, accordion, textarea, field, table, item): 44 demos.
  - DataTableDemo scores 58, at its baseline of 57.6.
  - Four item demos score 99.6–99.8 against a baseline of 100. An A/B run of `item` with the override off gives
    the same scores to the decimal, so the drift predates this task. It is filed as an issue for S9.
  - Everything else is at or above its baseline.
- `tools/check.sh` on the claimed paths: PASS. No better.tsv entry is needed, because no demo got worse.
