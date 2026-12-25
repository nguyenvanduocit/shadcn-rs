# T-424: CHART-VIEWPORT
> A chart pans and zooms over a long series (D357).

- **priority**: medium
- **effort**: L

## Criteria
- [ ] A chart pans and zooms over a long series (D357).

## Notes

- lane: normal
- status: parked
- round: 0
- note: Decided, not built.

### Open issues

- #258 (open, architectural) · 2026-12-02 · orchestrator · from APP-SHOW · owner CHART-VIEWPORT: crates/shadcn/examples/app/workplace.rs analytics: ChartXy takes owned labelled rows and exposes no pan/zoom viewport over a sample series. The app buckets one million samples by peak and constructs 50 rows per interval change. | 2026-12-26 triage: re-homed POST-RELEASE->CHART-VIEWPORT; read in the code at a96aefa3, still there
