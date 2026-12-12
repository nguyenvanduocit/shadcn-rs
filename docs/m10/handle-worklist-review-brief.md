# HANDLE-WORKLIST r1 review brief (engine lane, cap 3; r1 hunts, later rounds verify only)

## Canonical
- ADR-0054 §2.4, "Zero at rest by construction" (D414), and §7 item 6.
- After-layout work runs from a dirty worklist of handles. At rest there are 0 handle visits and 0 owner runs, and the
  cost does not grow with window rows.
- Builds on D428–D432 and D435–D436: publication only in the feedback step, getters versus commands, one end tolerance.
- Issue #922.
- Engineer's evidence: `docs/m10/handle-worklist-handoff.md`, with merge paths and contract-tests at the end. Steady
  instructions on message-scroller went from 188,045 to 151,062.

## Rules
- Read-only. Repros go only in your own `crates/<crate>/tests/poc_<tag>.rs`; delete them when you are done.
- No git writes, no /tmp, no full suites.
- Run filtered tests only, with `SHADCN_RS_AGENT=HANDLE-WORKLIST`.
- An IMPORTANT finding needs a code path and a repro you ran, plain and with `GUI_COLD_CHECK=1`.
- The IMA-INTRINSIC engineer may be editing `crates/gui/src/layout/engine/*`. Ignore those files.

## Hunt for
1. **A handle that should run but is not on the worklist (class 57 / missed publication).** Check every input:
   - wheel, trackpad and fling;
   - keys;
   - programmatic jumps, `reveal_child` and `scroll_to_end`;
   - splice, end space and row-height changes;
   - viewport resize and DPR change;
   - `set_end_tolerance` and `follow_end`;
   - a handle created, reset or disposed mid-frame;
   - forks and check frames;
   - several lists in one frame;
   - a list inside a leaving row.
2. **Worklist hygiene.** Look for:
   - a worklist that never drains (class 13 growth);
   - a handle visited twice in one pass;
   - order dependence between handles;
   - a panic in an owner effect leaving stale entries (class 1);
   - re-entry while draining (class 2).
3. **Cold equivalence.** Every step equals a cold rebuild, on seeded list-window edits.
4. **Referee independence (class 35).** Both broken variants must really fail, and the measure harness must count from
   outside the engine path.
5. **Cost.** At rest on message-scroller, at 1k and 100k rows, check that there are 0 owner runs, 0 handle visits and
   0 list steps. Also check that #1128 (GUI-SPAN) is caused by this task or is not.

## Verdict
PASS or FAIL. Classify each finding as IMPORTANT, NIT or file-as-issue, with file:line and the repro command.
