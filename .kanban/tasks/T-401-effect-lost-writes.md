# T-401: EFFECT-LOST-WRITES
> An effect that writes a signal behind a computed it read keeps hearing that signal.

- **priority**: high
- **effort**: S

## Criteria
- [ ] Scenario: Every outside write reaches the effect
  - Given an effect that reads a computed over a signal and writes that signal itself
  - When the signal is written five times from outside
  - Then the effect runs after each write, plain and with GUI_COLD_CHECK=1

## Notes

- lane: critical
- status: planned
- round: 0
- note: Cove's board has this as T-094. Reproduced there on 2026-12-22: five outside writes ran the effect 0 times.
- note: reactive/runtime.rs has had no commit since bf9beded (2026-12-16), so it is most likely still there at a96aefa3.
- note: #528 may be the same fault; not confirmed.

### Open issues

- #528 (open, minor) · 2026-12-05 · orchestrator · from CHATCN-B17 · owner EFFECT-LOST-WRITES: Uptime strip exposes a stale keyed each on a mounted signal update. Reproduced in uptime_strip_keeps_the_active_day_by_date_when_a_day_arrives using the retained 19-test observability executable. Changing day count from 10 to 12 updates the summary to 99.62 percent but keeps 10 rows. GUI_COLD_CHECK=1 reports two missing rows and ten stale row widths on frame 5. Re-run cargo test -p chatcn --test observability uptime_strip_keeps_the_active_day_by_date_when_a_day_arrives plain and cold. | 2026-12-26 triage: re-homed POST-RELEASE->EFFECT-LOST-WRITES; kept open, needs a run or a closer read to confirm
