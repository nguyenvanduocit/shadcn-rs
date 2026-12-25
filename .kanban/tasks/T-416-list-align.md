# T-416: LIST-ALIGN
> A list lands a row exactly where it was asked, at any size.

- **priority**: medium
- **effort**: M

## Criteria
- [ ] A list lands a row exactly where it was asked, at any size.

## Notes

- lane: normal
- status: parked
- round: 0

### Open issues

- #976 (open, minor) · 2026-12-11 · triage · from HEAD-SCROLL-FAILS · owner LIST-ALIGN: scroll_to_row(400) in a 10M-row list draws the row at y = 0.28125, so a press at y = 0.25 hits row 399. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1159 (open, minor) · 2026-12-13 · triage · from LIST-WINDOW-ROWS · owner LIST-ALIGN: The test list_anchor_referee_catches_over_deferring_widening panics on a missing scroll layout. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1160 (open, minor) · 2026-12-13 · triage · from LIST-WINDOW-ROWS · owner LIST-ALIGN: A seeded list test fails at seed 185, about 4.19M px down. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
