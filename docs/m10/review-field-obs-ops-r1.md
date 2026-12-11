You are an independent reviewer. Repo: /Users/firegroup/projects/shadcn-rs, uncommitted working tree. Read AGENTS.md.
READ-ONLY except one repro file `crates/gui/tests/poc_fo_<you>.rs` (Claude: `repro_`), deleted when done. No git
writes, no /tmp, filtered tests only. Prefix cargo with `SHADCN_RS_AGENT=FIELD-OBS-OPS`. Another engineer
(L2-COUNTS-A) edits crates/gui/src/layout/ meanwhile; a brief build break there is not this task's.
EVIDENCE: an IMPORTANT finding needs file:line, a repro and its run output; otherwise PLAUSIBLE.

## Scope
Task FIELD-OBS-OPS (issue 1002; decisions D300, D309, D317, D382, D385 in docs/decisions.tsv). Brief and results:
docs/m10/field-obs-ops-handoff.md. No engine code changed; the claim is that every field-obs count rise since
fb645505 is an op FIELD-ATTR (eddb43ad, D317) or FIELD-DETECT (71328eaa) started timing on purpose.
Files: crates/gui/tests/field_obs_measure.rs (new test `a_list_jump_times_the_rows_that_enter`, harness edits),
docs/m10/measures.tsv (appended field-obs rows at ef651096), docs/decisions.tsv (D383–D385).

## Look for
- Is the attribution right? Check with `git show eddb43ad 71328eaa e9a64200 314d0ef2` against crates/gui/src/profile*;
  is any op timed twice, or a rise hidden under "intended"?
- Does the new test actually prove counts follow rows entering, not rows scrolled or list length (class 13, class 28:
  is any bound looser than the step? does it compare like with like)?
- D300: are field_alloc / locks per frame really asserted at 0 in the harness, or only printed?
- The measures.tsv rows match D385 and the harness output; the harness edits leave no debug output behind.

## Verdict
PASS or FAIL, then `[IMPORTANT|NIT|PLAUSIBLE] file:line — what — repro (run) — fix`. Put the full report in your
final message.
