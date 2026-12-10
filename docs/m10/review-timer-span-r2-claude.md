# TIMER-SPAN r2 — Claude verify: PASS

I reran my r1 repros in `crates/gui/tests/poc_timer_span_r2_claude.rs` against the current tree (debug build), then deleted the file.
Record tuples are (frame, commit, page, cause_bits, inputs, input_ms, timers_ms, detectors).

- **C1 FIXED.** Click, then a 60 ms no-op timer before the frame: no commit-0 record. The frame is (2,2,0,134,3,0,66,0).
  It carries the click (cause bits, inputs 3) and the 66 ms, and steady-redraw does not fire. The live `take_due` path
  (visible timer, `take_due()`, then a long no-op timer) gives no commit-0 record and the frame (2,2,0,128,0,0,66,0).
  Code path: `component.rs` `frame_due`/mark → `wire::frame_requested_in` sets a per-window level `acc.pending`, which
  only a drawn frame clears (wire.rs `resolve`, `acc.pending |= due`; `finish` → `restart`).
- **C2 FIXED.** Window B's 30 ms idle timers inside A's dirty turns: no B record, and B's next frame has timers 0.
  At 60 ms each: four B commit-0 records (70, 63, 64, 60 ms, page B), and B's next frame has timers 0.
  `turn_end` resolves parked windows with `due=false`, so each window answers from its own `pending`.
- **C3 FIXED.** A's timer drains B's 60 ms timer: one record (3,0,page B,128,0,0,64,0). Time is now charged per
  window through `open_cat`/`close_cat` and the turn ledger (`charge` at each switch), not through the thread-wide
  `delivering`.
- **C4 FIXED.** Two long idle turns, then a frame: the (frame, commit) pairs are (1,1),(2,0),(3,0),(4,2), all unique
  (`finish`: `last+1`). `field_profile.Session` keeps 4 of 4 records.

**(a)** I hit no regression. One observation, not a finding: a drawn record's `frame` is `max(pipeline frame, last+1)`,
so after commit-0 records it runs ahead of `FrameReport.number`. In C2 B's frame is 7 while its commit is 3.
Every consumer I checked (rum.rs:335/397, incidents.rs:240, field.py) takes the number from the record itself.

**(b)** The rise is not from delivery spans, and it is not double counting. I decoded the last measured frame's block:
- keystroke: Handler 1, LayoutRun 1, Shape 1, Record 1 = timed 4, touches 8.
- scroll_one_row: Binding 3, Body 1, LayoutRun 2, Record 1 = timed 7, touches 14.

There is no MailAnswer or TimerRun in either. Each op matches the frame's own counts (layout_runs, shapes, records,
one handler), and touches = 2 × timed. The baseline row is stale: `measures.tsv` fb645505 (2026-12-09) has keystroke
`ops 0` with `layout_runs 1`. It predates FIELD-ATTR eddb43ad (`charge_timed` for layout, shape and record) and the
FIELD-DETECT/FEEDBACK commits. TIMER-SPAN's new code adds to the tally only through `deliver`'s span; `charge`,
`open_cat` and `close_cat` touch `Acc` only. I did not decode app_data or scroll_10k; the same code path applies.

**(c)** OUT-OF-SCOPE follow-up. A redraw only `app.rs` knows about (rehover, held scroll, motion) leaves
`pending` false. A long no-op timer then ends a commit-0 record, and the next drawn frame does not carry that time.
The stall is still recorded once, over budget and attributed to its site. What is at risk is the jank class of the
following shown frame (Compositor rather than UiCpu): a misdated attribution, not a lost record.
