# T-411: BACKDROP-ROOTS
> A backdrop read stops at the logical root, not at a physical layer (D360).

- **priority**: medium
- **effort**: M

## Criteria
- [ ] A backdrop read stops at the logical root, not at a physical layer (D360).

## Notes

- lane: normal
- status: parked
- round: 0
- note: Designed, not built.

### Open issues

- #774 (open, architectural) · 2026-12-09 · orchestrator · from BACKDROP-ISO · owner BACKDROP-ROOTS: Backdrop root selection for descendant reads still follows physical layer allocation. A fading ancestor that folds opacity for a single backdrop-filtered child has no layer, so that child can see the canvas beyond its opacity root. Conversely a transform-only ancestor isolated for a non-matrix drawable can make a descendant read stop at that layer. Issue 268 covers a backdrop owned by the isolated group itself. Follow-up: model logical backdrop roots independently of physical layers and add opacity-only and transform-only wrapper fixtures. | 2026-12-26 triage: re-homed POST-RELEASE->BACKDROP-ROOTS; designed or proposed, nothing built at a96aefa3
