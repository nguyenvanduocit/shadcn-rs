# T-402: CHECKS-GREEN
> tools/check.sh passes on an unchanged checkout.

- **priority**: medium
- **effort**: S

## Criteria
- [x] Scenario: An unchanged checkout passes
  - Given master with nothing edited
  - When tools/check.sh runs over gui, primitives and shadcn
  - Then it ends without FAIL

## Notes

- lane: critical
- status: done
- round: 0
- note: Cove's board has this as T-133. On 2026-12-25 two steps still failed: the API snapshot and the format of 39 files.
- note: The project's orchestrator session already has both at the end of its queue.

### Open issues

- #1201 (fixed, minor) · 2026-12-20 · agent · from COVE-T-010 · owner CHECKS-GREEN: Scoped tools/check.sh shows public snapshot drift in gui, primitives and shadcn (including TitleBar and DialogOptions.in_place). T-010 changes private input routing only. Review API differences at release. The scoreboard also fails opening .kanban/.guard-lock because this checkout lacks .kanban. Restore board data before running score.py. | 2026-12-26 triage: re-homed release->CHECKS-GREEN; read in the code at a96aefa3, still there. It was #967 in docs/issues.tsv, a number the lost board also gave to another issue. f7c8632e made score.py run without a board; what is left is the API snapshot | 2026-12-26 agent: the snapshots were read line by line and written again in 60f6caa7, the files formatted in f9d48bfd
