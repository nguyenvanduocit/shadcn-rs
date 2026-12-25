# T-415: GLIDE-ROW
> A virtual list glides to a row while rows are being measured (D362).

- **priority**: low
- **effort**: M

## Criteria
- [ ] A virtual list glides to a row while rows are being measured (D362).

## Notes

- lane: normal
- status: parked
- round: 0
- note: Designed, not built.

### Open issues

- #661 (open, long-term) · 2026-12-07 · engineer · from GUI-GLIDE · owner GLIDE-ROW: VirtualList::glide_to_row needs window-aware retargeting as row extents are measured, per D244 design note §3a. Keep scroll_to_row until that contract is designed. | 2026-12-07 engineer: re-homed LIST->POST-RELEASE: D244 leaves virtual-list glide outside this engine task pending a window-aware design. | 2026-12-26 triage: re-homed POST-RELEASE->GLIDE-ROW; read in the code at a96aefa3, still there
