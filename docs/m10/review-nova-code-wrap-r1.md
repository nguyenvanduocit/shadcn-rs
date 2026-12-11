You are an independent reviewer. Repo: /Users/firegroup/projects/shadcn-rs, uncommitted working tree. Read AGENTS.md.
READ-ONLY except one repro file `crates/gui/tests/poc_ncw_<you>.rs` (Claude: `repro_`), deleted when done. No git
writes, no /tmp, filtered tests only. Prefix cargo with `SHADCN_RS_AGENT=NOVA-CODE-WRAP`. Another engineer
(L2-COUNTS-B) edits crates/gui/src/layout/engine/ meanwhile; a brief build break there is not this task's.
EVIDENCE: an IMPORTANT finding needs file:line, a repro and its run output; otherwise PLAUSIBLE.

## Scope
Task NOVA-CODE-WRAP (issue 314; D185: verdict reference is shadcn React in Chrome; ADR-0019 text). Brief and results:
docs/m10/nova-code-wrap-handoff.md; research: docs/research-2026-12-11-nova-code-wrap.md. The change is one line in
crates/gui/src/text/mod.rs `TextSystem::shape`: `b.set_line_break_override(Some(parley::CHROMIUM_LINE_BREAK_OVERRIDE))`
for ALL text, plus three tests in crates/gui/src/text/tests.rs.

## Look for
- Text where Chrome's rule now gives a worse or wrong break than before for content gui renders: CJK and Thai (does
  the override touch dictionary/ideographic breaking?), URLs and paths in prose, numbers with units, emoji/ZWJ,
  non-breaking spaces (U+00A0, U+202F), soft hyphen, `white-space` modes other than pre-wrap (normal, nowrap),
  editable text (text field caret/selection mapping after a reflow: does editing still place the caret right?).
  Compare against what Chrome does (the override claims to be Chrome's rule; check its source in the cargo registry's
  parley 0.13 and its own test).
- Min-content / max-content agreement with lines (class 26), and that line clamping and balance still agree.
- Does any existing test or demo expectation silently change (e.g. a text test that hard-codes old breaks)?
- Cost: does the override add per-shape work (a table lookup per char) that matters on long text? (no full bench;
  a filtered existing text measure is fine).

## Verdict
PASS or FAIL, then `[IMPORTANT|NIT|PLAUSIBLE] file:line — what — repro (run) — fix`. Full report in your final message.
