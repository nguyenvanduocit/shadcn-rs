# T-412: LIST-CONTENT-INSET
> A virtual list has a scrolled inset at its start and end (D353).

- **priority**: medium
- **effort**: M

## Criteria
- [ ] A virtual list has a scrolled inset at its start and end (D353).

## Notes

- lane: normal
- status: parked
- round: 0
- note: Designed, not built.

### Open issues

- #363 (open, architectural) · 2026-12-03 · engineer · from STY-API · owner LIST-CONTENT-INSET: Issue 329: ListState and virtual_each_in do not expose a scrolled content start/end inset. The viewport decorator changes the viewport box, ListState offset_of starts row zero at zero, and end_space is used by anchoring. Add a virtual-list content inset contract covering extent, row offsets, retained prepend anchors and visibility, so MessageScrollerContent can expose React card padding. | 2026-12-26 triage: re-homed POST-RELEASE->LIST-CONTENT-INSET; read in the code at a96aefa3, still there
