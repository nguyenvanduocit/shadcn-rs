# T-409: L2F-ITEMS
> Flex and grid item fields leave Style for container slots (D396).

- **priority**: medium
- **effort**: L

## Criteria
- [ ] Flex and grid item fields leave Style for container slots (D396).

## Notes

- lane: normal
- status: parked
- round: 0
- note: chatcn's 1,769 calls (#1062, D401) went with the crate, so only gui, primitives, shadcn and the docs are left to move.

### Open issues

- #78 (open, architectural) · 2026-11-29 · orchestrator · from L2 · owner L2F-ITEMS: L2 remaining (D076 point 5, waits for K4GREEN to release callers): flex and grid item fields (flex_grow, flex_shrink, flex_basis, align_self, justify_self, grid placement) leave Style for container-held item params, with a debug report when a slot wins | 2026-12-07 orchestrator: re-homed M12->L2F: user-approved triage 2026-12-07: this is L2F's scope (item fields leave Style) | 2026-12-26 triage: re-homed L2F->L2F-ITEMS; read in the code at a96aefa3, still there
- #1063 (open, architectural) · 2026-12-12 · triage · from L2F-ITEMS · owner L2F-ITEMS: display, flex_direction and flex_wrap leave Style too. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; read in the code at a96aefa3, still there
