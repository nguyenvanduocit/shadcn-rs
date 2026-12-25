# T-419: LAYOUT-PROTOCOL
> Layout is one public protocol an app can write against (ADR-0052).

- **priority**: medium
- **effort**: L

## Criteria
- [ ] Layout is one public protocol an app can write against (ADR-0052).

## Notes

- lane: normal
- status: parked
- round: 0
- note: Proposed on 2026-12-12. Not accepted, not built.

### Open issues

- #1041 (open, architectural) · 2026-12-12 · triage · from EXTEND-ADR · owner LAYOUT-PROTOCOL: A public layout protocol in which the engine's own containers are written (ADR-0052). Its review issues 1044 to 1074 are answered in the ADR. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; designed or proposed, nothing built at a96aefa3
- #1092 (open, minor) · 2026-12-12 · triage · from SCROLL-OVERFLOW-RANGE · owner LAYOUT-PROTOCOL: The failure classes that ADR-0052 and ADR-0053 propose need final numbers when they are accepted. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; designed or proposed, nothing built at a96aefa3
- #1093 (open, architectural) · 2026-12-12 · triage · from SCROLL-OVERFLOW-RANGE · owner LAYOUT-PROTOCOL: The layout protocol's place step lacks in-flow bounds, an override and an origin. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; designed or proposed, nothing built at a96aefa3
- #1098 (open, architectural) · 2026-12-12 · triage · from LAYOUT-BRIDGE · owner LAYOUT-PROTOCOL: ADR-0052 section 3 still states a cap per node; D440 and D442 replaced it. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; designed or proposed, nothing built at a96aefa3
- #1138 (open, architectural) · 2026-12-13 · triage · from IMA-EDGE · owner LAYOUT-PROTOCOL: No dispatcher runs a user's layout yet; only the test harness calls it (layout/engine/cache.rs). | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; read in the code at a96aefa3, still there
- #1165 (open, minor) · 2026-12-13 · triage · from IMA-EXTENT · owner LAYOUT-PROTOCOL: A user layout that answers NaN needs its fault once the dispatcher exists. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; designed or proposed, nothing built at a96aefa3
