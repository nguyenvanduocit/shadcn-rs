# IMA-EDGE (IMA-EDGE-A) r1 review brief

Engine lane, cap 3. This is round 1, so you hunt. Codex and Claude review independently.

## Canonical decisions (read these first)
- **D442.** No per-node or per-edge count gate. Built-ins are bounded by construction. R5 runs on deep chains.
- **D443.** User layouts follow Compose's one-measure rule; K2 admission belongs to it. Budget: built-ins at most ×1.002 instructions.
- **D444, D445, D446.** The block rule, the wants-baselines bit, and "forwarding a limit is not reading it". Grid asks for baselines only from contributors.
- **D449.** Supersedes D447's implementation and D446's growth criterion. The D447 clamp is removed. The R5 gate is:
  - (a) four mutations on stationary chains;
  - (b) D446's rule only on in-domain chains, meaning every length is finite and below 2^25, judged by the referee's own Lengths walk;
  - (c) out-of-domain chains are gated only on the by-construction properties;
  - (d) the out-of-domain set is pinned as an exact list, and a chain that changes class fails.
- Sources: `docs/research-2026-12-13-measure-bound.md` §11–§16, ADR-0055 §7, ADR-0052, and `docs/m10/ima-edge-handoff.md`. The final state is in the sections "r1 after D449" and "perf". Committee brief: `docs/m10/committee-r5-loop-brief.md`.

## What the task claims
- K2 admission: one projected question per child per run, refused identically in every build.
- K3: removes `ima::bounds` and the per-node model.
- Fixes #1139, #1142 and #1143.
- Grid baseline contributors, with cyclic percentage exclusion.
- `In::forwarded_height` and `consume_limit`. LIMIT propagation on hits.
- The D449 R5 gate. #1152 (API) and #1153 (idle trace scopes, now ×0.996 against pre-EDGE).
- 674 seeds × 25 states give 0 repeats, 0 second layouts and 0 unequal merges. Chrome, 6,688 Taffy fixtures and keys pass.
- Issues it resolves: #1127, #1133, #1137, #1139, #1142, #1143, #1145, #1148 (R5 part), #1152, #1153.

## Hunt for (each needs a code path and a repro you ran, or it is PLAUSIBLE)
1. **Forwarding vs reading (D446).**
   - Can a value that is forwarded and then *used* locally escape `consume_limit`? A stretch, a percentage resolution, a line break, a ratio or an intrinsic keyword are candidates. That would give a key missing a read (class 62).
   - Run the D441 broken variants on the new paths.
2. **LIMIT propagation on cache hits.** A hit must carry exactly the child's recorded reads, never more and never fewer. Check this on both the basis probe and the cross probe.
3. **Grid baseline contributors.** Selection must match the Chrome and Taffy rule:
   - the first occupied row, and the alignment group or fallback;
   - cyclic percentage exclusion over fixed, intrinsic, fractional, implicit, repeated and spanning rows;
   - placement after auto-placement in both paths.
   Find a grid that picks the wrong contributor, or one that asks a non-contributor.
4. **K2 admission.** Check each of these:
   - The refusal is identical in debug and release.
   - The fault answer names the cause.
   - A built-in never trips it.
   - Escalation Width → Size → Layout is allowed.
   - `content_widths` is exempt.
   - Ordinary wrong user code leaves the engine correct (threat model): a panic in measure, re-entry, a second distinct proposal.
5. **The D449 referee.**
   - Is the domain classification independent of engine output?
   - Does the pinned list catch a chain that changes class? Try a bug that inflates lengths.
   - Are the four mutations really caught?
   - Is any seed dropped?
6. **K3 removal.** Nothing that still needed `ima::bounds` lost coverage. The transition count tests moved to IMA-GATES on purpose.
7. **The #1153 fix.** Idle trace scopes cut from 140,006 to 1. Check that tracing still records when it is enabled, and that the fix hides no work. Misses must stay at 140,005 and leaf measures at 60,000.
8. **General.** Library code must not panic or silently change a value. Each step must equal a cold rebuild.

Counts that are over the old bound are informational (D442). Do not report them as findings.

## Rules
- Read-only. Repros go only in your own `crates/gui/tests/poc_ima_edge_<you>.rs`, deleted after.
- Prefix cargo with `SHADCN_RS_AGENT=IMA-EDGE` (the task's warm build key, D348).
- Filtered tests only, plain and with `GUI_COLD_CHECK=1`. No full suites, no git writes, no /tmp.
- Classify each finding as IMPORTANT, NIT or PLAUSIBLE, and give a verdict of PASS or FAIL.
- Codex writes `docs/m10/review-ima-edge-r1-codex.md`. Claude returns its report as text.
