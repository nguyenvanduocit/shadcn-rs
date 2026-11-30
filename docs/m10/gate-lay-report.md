# GATE-LAY report (orchestrator, 2026-11-30)

**GO.** The family ports (form, overlay, menu, data, content) may start, at most two at once (D120).

## Conditions

These follow D133, a ruling by performance-dx-lead.

- **Code.** HEAD `6cc17ae8` plus the working tree. S9C (another session) has uncommitted style edits in tabs, select and accordion. They cannot be excluded without stash or worktree, both of which are forbidden. Command and badge are clean results. Tabs and select are judged with S9C's edits in.
- **Load.** `16:44 load 6.41 8.56 10.74` at the start, `16:45 load 19.45 12.37 12.02` at the end. Six cargo processes from other projects were still running. The quiet-load checks are waived. Instructions and allocations decide; timings are WARN only (D114). A quiet timing re-run is filed for RELEASE.

## Lay (the GATE no-go, issue 145)

LAY-OVERFLOW (`1b473264`) fixed it. `score.py --measure` on `6cc17ae8` ran 32 cases with 0 regressions and 0 failed commands. The in-box rename now takes 4 calls and 2 misses, the same at 100, 1,000 and 10,000 rows (D128). Root-owned icons take 1 call.

## Bench (`bench.sh tabs select command badge`, then `--prev`)

| Page | Run A | Run B | Allocations/frame (B0) | Instructions vs B0 |
|---|---|---|---|---|
| badge (control) | PASS | PASS | 1 (1) | +61.1% |
| command | PASS | PASS | 3 (6) | +110.5% |
| select | PASS | PASS | 50 (51) | +30.7% |
| tabs | PASS | PASS | 3 (3) | +52.3% |

Run B against run A: 0 slower, 0 faster, all within the noise floor. Worst steady p95 is 0.01 ms against a 16 ms budget.

## Blockers (perf-gate-lay-plan.md)

1. **Budget.** Clear. 0 FAIL in both runs.
2. **Allocations.** Clear. No page is above B0. Command fell from 6 to 3, select from 51 to 50.
3. **Quiet rise with no payoff.** Does not apply. The badge control, which the slice did not touch, rose +61%, well past +20%. So the instruction rise is engine-wide since B0 (`1010dd0a`), not the slice's. It is recorded on issue 146 (M12, long-term) for the RELEASE bench.
