# T-414: VIEWPORT-ESTIMATE
> A list's first window is built for the tightest viewport it knows (D361).

- **priority**: low
- **effort**: S

## Criteria
- [ ] A list's first window is built for the tightest viewport it knows (D361).

```gherkin
Scenario: Issue #1244
  Given a chat of 20 turns in a message scroller at Mac window size
  When it opens
  Then its layout settles below the 4-pass limit
```

## Notes

- lane: normal
- status: parked
- round: 0
- note: Designed, not built: FIRST_VIEWPORT is still 600 at list/virtual_list.rs:74.

### Open issues

- #1244 (open, minor) · 2026-12-27 · agent · from cove · owner VIEWPORT-ESTIMATE: Opening a 20-turn chat at Mac size reaches the 4-pass layout limit: post-layout writers message_scroller.rs:518 and :520, with or without `before`. Found by Cove's session at 25793bcf; not run here. No card owns the message scroller; it is filed here because it is about what a list settles to as it opens.
- #832 (open, minor) · 2026-12-09 · engineer · from RESIZE-SYNC-FOLLOW · owner VIEWPORT-ESTIMATE: At 240 px height, the resize fixture places 61 rows against a 25-row budget computed from that viewport and its normal overscan. The first window uses FIRST_VIEWPORT=600 in list/virtual_list.rs:1223, and compute_at retains the larger built window when it covers later needs. The D305 width-resize harness now starts at the 600 px bootstrap height and gates the stated budget there. Review the startup viewport estimate or retained overscan contract for smaller viewports separately. | 2026-12-26 triage: re-homed architect->VIEWPORT-ESTIMATE; read in the code at a96aefa3, still there
- #576 (open, minor) · 2026-12-05 · orchestrator · from CHATCN-B19 · owner VIEWPORT-ESTIMATE: gui list: a virtual_each_in list sized with ListState::fit_rows(Some(192 px)) still builds about 51 rows on mount (the 600 px FIRST_VIEWPORT estimate plus overscan), not the 8 rows in view; seen in chatcn knowledge::crawl_progress's log (tests/knowledge/ingest.rs crawl_progress_log_keeps_its_limit_and_shows_waiting_when_empty asserts <= 64). Bounded, but a fit list should window by its fit height. | 2026-12-26 triage: re-homed POST-RELEASE->VIEWPORT-ESTIMATE; read in the code at a96aefa3, still there
