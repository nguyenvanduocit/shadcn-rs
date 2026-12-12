# FOLLOW-WITHIN r1 review brief (engine lane, cap 3; r1 hunts, later rounds only verify)

## Canonical sources
- ADR-0054, the section "One follow tolerance, owned by the engine (D435, amends D412 and D429)".
- D435: `Stick::End { within }` and `ScrollHandle::follow_end_within(px)` decide release, re-arm and following growth
  by one test, "within `within` px of the end". `at_end` is a tracked output. message-scroller declares 8 px and chatcn
  `follow_while` declares 2 px; both drop their own logic.
- Issue #1122: a 1 px wheel stopped following (1603 vs 1699).
- Engineer's evidence: `docs/m10/follow-within-handoff.md`. The merge paths and the contract-tests line are at the end.

## Rules
- Read-only. Write repros only in your own `crates/<crate>/tests/poc_<tag>.rs` files, and delete them when done.
- No git writes, no /tmp, no full suites. Run filtered tests only, with `SHADCN_RS_AGENT=FOLLOW-WITHIN`.
- An IMPORTANT finding needs a code path and a repro you ran, plain and with `GUI_COLD_CHECK=1`.
- Sub-visible numeric differences are NIT.
- Another engineer (IMA-INTRINSIC) may be editing `crates/gui/src/layout/engine/*` at the same time. Ignore those files.

## Hunt for
1. **One test.** Find any path where release, re-arm, follow-on-growth or `at_end` use a different comparison:
   0 vs `within`, `<` vs `<=`, device px vs logical px, before vs after clamp, fractional DPR (0.75, 1.5, 2).
2. **Every input.** Wheel, trackpad, fling and momentum, keys (PageUp, End, Home), scrollbar drag, programmatic jumps
   and `reveal_child`. Check that each one releases or re-arms by the tolerance. Check how a held Row with `then_end`
   interacts with `within`.
3. **Edges.** `within` larger than the viewport, `within` 0, content shorter than the viewport, end space above 0,
   a list whose extent shrinks under the tolerance, and an owner that changes `within` while following.
4. **Callers.** message-scroller (the 8 px cases, the anchored hand-off, auto_scroll off), the chatcn streaming panes,
   and conversation.rs if it was moved. Check that no component keeps its own predicate (classes 59 and 60).
5. **Referee independence (class 35).** The three broken variants must really fail. Referees must judge from the
   presented frame and the test's own model.
6. **Cost.** 0 owner runs at rest. No new allocation in a steady frame.

## Verdict
PASS or FAIL. Classify each finding as IMPORTANT, NIT or file-as-issue, with file:line and the repro command.
