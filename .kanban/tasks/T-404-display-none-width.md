# T-404: DISPLAY-NONE-WIDTH
> A text shown again in the frame its content changes is measured anew.

- **priority**: medium
- **effort**: S

## Criteria
- [ ] A text shown again in the frame its content changes is measured anew.

## Notes

- lane: normal
- status: parked
- round: 0

### Open issues

- #432 (open, minor) · 2026-12-04 · orchestrator · from CHATCN-B02 · owner DISPLAY-NONE-WIDTH: gui (or chatcn content markdown): a text whose content changes in the same frame its ancestor goes from display:None to shown keeps its old measured width under incremental layout (cold rebuild measures the new text). Seen in compare-responses stacked mode on a reorder ('Beta draft' 77px incremental vs 69px cold). Worked around in compare_responses.rs by keying each column body by response id; repro: revert that dynamic_view and run review_r1::compare_responses_stacked_view_keeps_the_response_shown_after_a_reorder with GUI_COLD_CHECK=1. | 2026-12-26 triage: re-homed POST-RELEASE->DISPLAY-NONE-WIDTH; kept open, needs a run or a closer read to confirm
