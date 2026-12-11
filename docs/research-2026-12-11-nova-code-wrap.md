# NOVA-CODE-WRAP: where a line may break (issue 314; ADR-0019 text; D185)

## The contract
A wrapped line breaks only at a soft wrap opportunity, and gui must choose the same opportunities that Chrome
does, because the verdict reference is shadcn React in Chrome (D185). CSS Text 3 §5 leaves the exact
opportunities to the UA ("does not fully define where soft wrap opportunities occur"). The reference is
therefore Blink's breaker, not UAX #14.

## What gui did
`TextSystem::shape` (crates/gui/src/text/mod.rs) builds every Parley layout with no line-break override, so the
soft wrap opportunities are ICU's UAX #14 defaults. Layout, paint, min-content (`calculate_content_widths`),
the pretty and balance breakers, and clamp all read that one analysis of the one shaped layout. No second path
makes the break judgement (failure class 26).

## Peers
- Parley ships Chromium's rule: `references/parley/parley_engine/src/break_overrides.rs:59-91`
  (`chromium_override`), with its ASCII pair table at `:272-311` (`AsciiLineBreakTableBuilder::chromium`).
  It cites Blink's `LazyLineBreakIterator::NextBreakablePosition` (text_break_iterator.cc l.282-303) and the
  table in `character_property_data_generator.cc` l.449-495. Blink breaks after every run of spaces, even before
  `:`, `)`, `]` or `/`, which UAX #14 LB13 forbids (`:350-360`, `chromium_ignores_uax_14_lb13`). It never
  breaks after `/` before a letter, which ICU allows (`:372-382`; ICU's default break in "ab/cd" is shown by
  `references/parley/parley/src/tests/test_analysis.rs:185-196`).
- Parley checks the rule against recorded Chrome breaks:
  `references/parley/parley_tests/tests/linebreaking_matches_chrome.rs:107-110`. Chrome also judges fit against
  the width plus 1/64 px and in 16.16 fixed point (`:12-20`, `:32-49`). That difference is sub-pixel and is not
  the cause here (see below).
- Two Parley-based peers turn the rule on for all text:
  `references/rune/crates/rune-text/src/layout/shape.rs:262-266` ("so `number }` wraps before `}` rather than
  before `number`") and `references/gpui-ce/crates/gpui_ce_parley/src/text_system.rs:2027`.
- Firefox keeps ICU's defaults (break_overrides.rs:52-55), so the rule is Chrome's own. Chrome is our reference.

## The two cases, by the rule
Geist Mono advances 0.6 em, which is 7.2 px at 12 px.
1. CodeBlockTraceDemo, 398 px, which holds 55.3 characters: "Error: listen EADDRINUSE: address already in use :::3000".
   "…in use" is 48 characters and ":::3000" follows a space. Under UAX #14 LB13 (× IS, even after spaces) there is
   no opportunity before ":::3000", so "use :::3000" is one unit. The line would run to 56 characters, so ICU
   breaks before "use". Blink breaks after the space and keeps "use" on line 1. Hanging the trailing space is
   not the cause: Parley already hangs it (`metrics.hanging_advance`, used by `probe`).
2. TestResultsDemo, 278 px, which holds 38.6 characters: "  at Object.<anonymous> (src/payment.test.ts:58:22)".
   ICU breaks after "/" before "p", so the line ends at "(src/" (29 characters). Blink's table has no break after
   "/" or "(", and the space before "(" is an opportunity, so Blink breaks before "(src/".

## The rule adopted
Use Chromium's line-break override (`parley::CHROMIUM_LINE_BREAK_OVERRIDE`) in the one builder that shapes every
piece (`TextSystem::shape`). This is the proven rule two peers ship and Parley tests against Chrome. The failure
it avoids is ICU's UAX #14 defaults diverging from Chrome on ASCII punctuation: LB13 after spaces, and breaks
after `/`. Non-ASCII pairs keep ICU, as in Blink. No new design is needed, and no project goal is left uncovered
by the peers' rule.

Revisit if verdict shows a page where Chrome breaks differently around ASCII punctuation. That would mean the
override's table has drifted from Blink's.
