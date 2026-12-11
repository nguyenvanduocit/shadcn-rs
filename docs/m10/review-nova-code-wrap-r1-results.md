# NOVA-CODE-WRAP r1 review: Codex PASS, Claude PASS

## Codex: PASS
- Checked parley 0.13's ASCII table against Blink's generator and parley's recorded-Chrome test.
- In the verdict Chromium, a DOM Range on byte 10 of "read src/payment now" moved lines 2 → 1 → 2 at widths
  100 → 160 → 100 px under normal and pre-wrap, and stayed on line 1 under nowrap. gui gave the same line changes,
  hit byte 10 at each width, and the selection stayed on the caret's line.
- min-content equals the unwrapped width for NBSP, U+202F, a ZWJ emoji and "src/pay". Japanese, Thai and soft hyphen
  keep their internal break opportunities.
- Balance and clamp use the same builder. The cost is one callback per eligible pair, with no allocation, and a
  shape-cache hit skips it.
- [NIT] mod.rs:970: the comment says "never breaks" after "/". With overflow-wrap: break-word, an emergency break can
  still fall there. Say "supplies no soft wrap opportunity".
- [NIT] research note:47: "non-ASCII pairs keep ICU" holds only outside the space rule, which allows a break after
  U+0020 before any non-space.

## Claude: PASS
- The override changes only the line-break flag, so word and grapheme boundaries stay the same.
- It does not touch CJK, Thai, emoji/ZWJ, NBSP, U+202F, soft hyphen, mandatory breaks or inline boxes. gui never sets
  `Anywhere` or `BreakAll`.
- One path decides every break (lines, min-content, pretty, balance, clamp, caret). The other Analyzers (access.rs,
  case.rs, edit.rs) read only word and grapheme boundaries.
- Repro (deleted): URL, tab, pipe, NBSP, Thai, CJK and ZWJ cases; on the reflowed issue-314 line, caret, hit-test,
  LineEnd and Down all land right.
- No old expectation changed: no fixture text or snapshot contains a pair the override changes.
- Cost, release build, analysis step only: 29.27 → 31.71 ns/char (×1.084).
- [NIT] Tabs: the override forces a break only after ' '; Blink also breaks after '\t'. This predates the change.
  Filed as a POST-RELEASE issue.
- Out of scope, filed as 1012: a soft hyphen draws no hyphen, and min-content leaves the hyphen's width out. This
  predates the change.

Both comment and note NITs are wording only and are left as is.
