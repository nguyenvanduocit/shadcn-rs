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

```gherkin
Scenario: Issue #1249
  Given a thread that follows its end, with long replies that were read before
  When its last six replies fold to one line each
  Then the first frame drawn has its last row at the bottom of the view
```

## Notes

- lane: normal
- status: parked
- round: 0
- note: Designed, not built: FIRST_VIEWPORT is still 600 at list/virtual_list.rs:74.

### Open issues

- #1244 (open, minor) · 2026-12-27 · agent · from cove · owner VIEWPORT-ESTIMATE: Opening a 20-turn chat at Mac size reaches the 4-pass layout limit: post-layout writers message_scroller.rs:518 and :520, with or without `before`. Found by Cove's session at 25793bcf; not run here. No card owns the message scroller; it is filed here because it is about what a list settles to as it opens. | 2026-12-28 agent: the field shows it on 00649b76, eab2f039, 25793bcf, b674e35b and 6939273f, and not only at opening: one 6.3-hour Mac run on b674e35b counted 697 more frames at the limit (about 111 an hour), its first after 13 minutes. No other site is named (docs/m10/field-followup-2026-12-28.md). | 2026-12-28 agent: investigated, no source changed. The list's own settling takes the rounds and the scroller's late write takes the last one; in seeded walks the rows of all 123 reported frames were right. The frames that draw wrong say nothing (#1249). Remedies, advice and a failing test: docs/m10/proposal-1244-pass-limit.md
- #1249 (open, minor) · 2026-12-28 · agent · from #1244 · owner VIEWPORT-ESTIMATE: a list that follows its end can draw one frame with a gap below its last row, and nothing reports it. Six replies of 1,000 px that were read before fold to 24 px in a view 560 px high: the first frame ends its rows at 304 px, the next is right. The list picks its rows by the heights it last measured, builds a few more each round, and reaches the 4-pass limit before the view is full; the report at the limit needs an effect that wrote, and there is none. Reproduced in a Scenario on 3d57b3bb; the remedies are in docs/m10/proposal-1244-pass-limit.md. | 2026-12-28 agent: a list that wants another window or offset now has up to 8 rounds (D558); wrong frames in the four seeded walks went from 27 to 7 and none is new (tests in crates/shadcn/tests/pass_limit.rs). Left: (1) seeds 58, 97 and 120 following the end, in the scroller and in the bare list, and seed 97 in the bare list with the reader scrolled up. All have rows that learn their height only after their content is measured: the list is content with the provisional height and asks for no round. Five of the 7 show one row or none for a frame. (2) Twelve such replies folding leave 32 px blank for one frame, as each round finds one row. Eight rounds for every writer would fix (1), and was refused: an effect that feeds on its own output would cost twice the layouts in every frame.
- #832 (open, minor) · 2026-12-09 · engineer · from RESIZE-SYNC-FOLLOW · owner VIEWPORT-ESTIMATE: At 240 px height, the resize fixture places 61 rows against a 25-row budget computed from that viewport and its normal overscan. The first window uses FIRST_VIEWPORT=600 in list/virtual_list.rs:1223, and compute_at retains the larger built window when it covers later needs. The D305 width-resize harness now starts at the 600 px bootstrap height and gates the stated budget there. Review the startup viewport estimate or retained overscan contract for smaller viewports separately. | 2026-12-26 triage: re-homed architect->VIEWPORT-ESTIMATE; read in the code at a96aefa3, still there
- #576 (open, minor) · 2026-12-05 · orchestrator · from CHATCN-B19 · owner VIEWPORT-ESTIMATE: gui list: a virtual_each_in list sized with ListState::fit_rows(Some(192 px)) still builds about 51 rows on mount (the 600 px FIRST_VIEWPORT estimate plus overscan), not the 8 rows in view; seen in chatcn knowledge::crawl_progress's log (tests/knowledge/ingest.rs crawl_progress_log_keeps_its_limit_and_shows_waiting_when_empty asserts <= 64). Bounded, but a fit list should window by its fit height. | 2026-12-26 triage: re-homed POST-RELEASE->VIEWPORT-ESTIMATE; read in the code at a96aefa3, still there
