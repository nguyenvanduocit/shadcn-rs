# RATIO r1 review brief (engine lane, cap 3; r1 hunts, later rounds only verify)

## Canonical sources
- D426.
- `docs/research-2026-12-12-layout-bridge-root.md` §9, "Aspect ratio has one owner".
- `crates/gui/src/layout/engine/ratio.rs` holds the four ratio functions: transfer, transferred_min_max,
  automatic_minimum (with every CSS Sizing 4 §5.1 precondition, including min auto) and initial_block_size (the
  percentage basis children use).
- Every formatting context calls ratio.rs, and a check.sh scan bans ratio arithmetic anywhere else.
- The referee is a Chrome golden matrix over formatting contexts × the CSS Sizing 4 §5 conditions.
- Failure class 58.
- Issues 1102, 1103, 1104 and 1108.
- The engineer's evidence is in `docs/m10/ratio-handoff.md`; its merge paths and contract-tests line are at the end.
- ADR-0055 and L2F-BASELINE (e727091c): a ratio box is measured at its tentative height and laid out once.

## Rules
- Read-only. The only files you may write are your own repros, `crates/gui/tests/poc_<tag>.rs`. Delete them when you
  are done.
- No git writes, no /tmp, no full suites. Run only filtered tests, with `SHADCN_RS_AGENT=RATIO`.
- An IMPORTANT finding needs a code path plus a repro you ran, plain and with `GUI_COLD_CHECK=1`. Without a run repro
  it is PLAUSIBLE.
- Sub-visible numeric differences are NIT.
- Another engineer (ON-LAYOUT-REMOVE) may be editing scroll, list and chatcn files at the same time. Ignore those files.

## Hunt for
1. **Chrome correctness beyond the matrix.** Try a ratio box in every formatting context: block, flex row and column,
   wrap, grid, typed row, column and stack, absolute, the root. Cross that with min, max, min:auto vs min:0,
   box-sizing, padding and border, percentage children, and auto vs definite sizes. Find any cell where the result
   differs from Chrome 145. If you can render it in Chrome, cite the computed size.
2. **One owner.** Look for ratio arithmetic that still lives outside ratio.rs, and for any way the check.sh scan can be
   bypassed: helper aliases, ratio math through calc, inverse ratios.
3. **Cold rebuild.** Check that seeded edits that toggle the ratio, min/max or the context keep every step equal to a
   cold rebuild. Also check that one layout per node per pass still holds.
4. **Referee independence (class 35).** The Chrome matrix must be real Chrome output, not values generated from our
   engine. Each of the two broken variants must really fail.
5. **Cost.** `layout_bench` 5000 must stay at 170,007 misses and 60,000 leaf measures, with no new allocation in a
   steady frame.

## Verdict
PASS or FAIL. Classify each finding as IMPORTANT, NIT or file-as-issue, and give its file:line and repro command.
