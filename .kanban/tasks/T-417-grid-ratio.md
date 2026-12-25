# T-417: GRID-RATIO
> General grids size ratio and fr items as Chrome does (#1121).

- **priority**: medium
- **effort**: L

## Criteria
- [ ] General grids size ratio and fr items as Chrome does (#1121).

## Notes

- lane: normal
- status: parked
- round: 0
- note: Two known differences are pinned in the tests: KNOWN_BUGS in tests/chrome_layout.rs and an ignored ratio test.

### Open issues

- #1121 (open, architectural) · 2026-12-13 · triage · from RATIO · owner GRID-RATIO: Taffy fixes both sizes of a grid item with a ratio before the item answers (D434). | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; read in the code at a96aefa3, still there
- #1144 (open, minor) · 2026-12-13 · triage · from IMA-EDGE · owner GRID-RATIO: A descendant with a ratio at 50% height is 56x21 where Chrome gives 84x42 (fixture fr_wrap_1139). | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1163 (open, minor) · 2026-12-13 · triage · from IMA-EXTENT · owner GRID-RATIO: 1fr and 2fr tracks expand into a width saturated at 2^25 px where Chrome declines (extent_fr_grid). | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; read in the code at a96aefa3, still there
- #1164 (open, minor) · 2026-12-13 · triage · from IMA-EXTENT · owner GRID-RATIO: Taffy expands fr tracks at a definite fit-content width where Chrome does not. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
