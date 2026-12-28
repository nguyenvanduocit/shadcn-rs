# T-447: FIELD-FOLLOWUP
> Follow the 12–26 December Datadog findings through to the screen and the field reports.

- **priority**: high
- **effort**: L

## Criteria
- [x] A keyboard search exposes the whole matching option in both placements (#1217).
- [x] A turn containing a nested list has its own position and retains the nested items.
- [x] Inspect the layout limit, remount, input latency, scroll work, waste and redraw reports against their detectors and real workloads.
- [x] Attribute incidents to a build and a page without collecting user content.

## Notes

- lane: normal
- status: done
- round: 1
- note: [Field evidence and validation](../../docs/m10/field-followup-2026-12-26.md), D541–D543. After Codex review, made the retained turn move on every wheel and watched the creation of a loose Git ref. No confirmed IMPORTANT finding.
- note: The scoped verdict repeated #464. PERF-1 owns #1232–1235 under D475. Measuring the effect in deployed apps requires sessions from new builds.
- note: [The field data after it](../../docs/m10/field-followup-2026-12-28.md), 26–28 December. New: #1245, #1246 (TELEMETRY-NITS). Evidence added to #130, #930, #1232–1235, #1243 and #1244.
