# HANDLE-WORKLIST r1 · Codex

Reviewed the handoff merge paths against a3f9ba7b, including the new
`worklist.rs`. The resting cost meets D414 on MessageScroller. Three
publication and scheduling defects block the change. All five failing
cases below reproduced on macOS in both debug modes.

## Repro commands

Each finding names its tests in the first pair of commands. Both runs
reported the same five failures and three passes. The second pair passed.
I removed the temporary integration tests after review as required.

```sh
SHADCN_RS_AGENT=HANDLE-WORKLIST cargo test -q -p gui --test poc_hw_r1_codex hw_ -- --nocapture --test-threads=1
GUI_COLD_CHECK=1 SHADCN_RS_AGENT=HANDLE-WORKLIST cargo test -q -p gui --test poc_hw_r1_codex hw_ -- --nocapture --test-threads=1
SHADCN_RS_AGENT=HANDLE-WORKLIST cargo test -q -p shadcn --test poc_hw_measure_codex hw_message -- --nocapture --test-threads=1
GUI_COLD_CHECK=1 SHADCN_RS_AGENT=HANDLE-WORKLIST cargo test -q -p shadcn --test poc_hw_measure_codex hw_message -- --nocapture --test-threads=1
```

## IMPORTANT 1 · A mark made during feedback can outlive the frame

`crates/gui/src/app.rs:1158-1164,1197-1207,2213-2224` drains a snapshot.
The busy decision checks requests and ordinary layout work. Inserting a
new job at `crates/gui/src/focus.rs:463-465` alone sets neither. Two
commands call only `mark_feedback` for work that needs another pass.

- **hw_fit_sibling** (`crates/gui/src/list/virtual_list.rs:2487-2494,3297-3300,3322-3327`).
  In a 300×220 scenario, stack a 100 px tracked scroller with a 300 px
  child above an eight-row virtual list of 20 px rows fitted to 100 px.
  Settle twice. Watch the first handle's `wheels()` and call
  `list.fit_rows(Some(60.0))` in the watcher. Hover (25, 25) and send
  `Input::Wheel { dx: 0., dy: -20. }` at the leading edge. The reaction
  frame ends after one pass and one handle visit. Both the actual viewport
  box and `viewport_height()` are still 100. Forcing an idle frame changes
  them to 60. The old walk would reach the later list after the setter
  invalidated its settled cache. The new batch omits that clean sibling.
- **hw_edge_request** (`crates/gui/src/scroll.rs:837-846,1295-1300,1349-1355`).
  Use the same input, with a second 100 px scroller over 300 px of content
  already settled at 200 via `scroll_to_end()`, follow off. The watcher
  calls `b.scroll_to((0., 500.))`. Let the reaction frame finish, then
  grow B's child to 500 in a separate turn. B jumps to 400. Inserting one
  idle frame before growth costs one handle visit and leaves B at 200.
  Only that extra plan pass retires the speculative offset. The edge
  request logic predates this diff. The added mark still leaves work on
  the next idle frame and the result depends on whether that frame ran.

Make feedback requests that need another pass participate in the busy
decision under D431 and D432. Cover both sibling orders, an otherwise
idle edge input, and growth in the same turn versus a later turn.

## IMPORTANT 2 · A subscribed handle can lose its route to feedback

`crates/gui/src/scroll.rs:1185-1191` accepts marks only from
`Attachment::Mounted`. That field records one placed scroller.
`crates/gui/src/paint.rs:1556-1563` and `crates/gui/src/scroll.rs:908-919`
clear it when that mount disappears. A subscription can still exist in
`crates/gui/src/layout/frame.rs:1735-1744`. The reverse index cannot help
when the handle never enters the set at `crates/gui/src/app.rs:2148-2154`.

- **hw_duplicate** (`crates/gui/src/interact.rs:3203-3207`,
  `crates/gui/src/scroll.rs:1148-1159`). Stack two 100×100 scrollers
  with 300 px children sharing one handle in a 300×200 scenario. Wrap
  only the second in `show`. Settle, hide the second and settle. Hover
  (25, 25) over the retained first scroller and send a −20 px UI wheel
  at the top. The event requests redraw, but after a frame `wheels()`
  is 0 instead of 1. A +20 px wheel and another frame yield two steps
  and offset 20. Both inputs were accepted. The first publication was
  missed until movement forced a new placement.
- **hw_reset_after_overflow** (`crates/gui/src/scroll.rs:649-659`,
  `crates/gui/src/layout/place.rs:704-708,825-846`). Keep
  `track_scroll(&h)` on a 100 px box with a 300 px child. Bind overflow
  to a signal, change Scroll to Visible and settle. Confirm there is no
  scroll box. Call `h.reset()` in a new turn and settle again. The live
  geometry read through `command` is empty, yet `h.layout()` still
  returns the previous geometry. Reset cleared the cache and set dirty,
  but the subscription received no feedback.

Track feedback eligibility for the lifetime of the subscription, including
removal of one duplicate. Keep the separate late-command checks for an
actually unmounted scroller. Test both transitions without a fresh placement.

## IMPORTANT 3 · Pressing the thumb releases a row hold silently

`crates/gui/src/list/virtual_list.rs:3707-3713` calls `show_thumb` on
drag start. Lines 3663-3679 change `Stick::Row` to `Free` and bump only
for released alignment rows. The new write path at lines 1910-1921
marks pins and alignment changes. A stationary press supplies no wheel
mark or offset change. The getter at
`crates/gui/src/list/virtual_list/outputs.rs:278-280` keeps the old policy.

**hw_thumb_start** used a 300×100 viewport with eight 20 px rows. Wheel
20 px to show the thumb, then set a row hold with row and key 6, Start,
zero margin, WhileGrowing and `then_end: false`. Settle twice. Hover at
the centre of `virtual-list-thumb` and send MouseDown alone. Dispatch
reported drag start. After the press frame and an idle frame, `command`
read Free while `stick()` still reported Row(6). Changing only the end
tolerance to 2 and settling published Free. Mark the policy transition
itself and check the press before movement or release in the generator.

## Other checks

- **Cost and independence.** The external `hw_message` probe used the
  400×600 MessageScroller with alternating 40/120 px rows, a separate
  watcher of view, wheels and stick, and phase counters around four
  resting frames. At both 1,000 and 100,000 messages the totals for
  callbacks, handle visits, list steps and plan visits were (0, 0, 0, 0).
  A jump to row 0 produced (1, 1, 1, 1) at each size. This corroborates
  the fixture's own callback counter at
  `crates/shadcn/src/message_scroller.rs:506-514,1227-1255` and the
  recorded zeros in `docs/m10/measures.tsv:75114-75121`.
- **Cold equivalence and class 35.** `hw_seeded` passed 24 edits each
  for seeds 922 and 1128 with UI wheels, jumps and idle steps. It read
  the actual top text row from window coordinates and checked model
  displacement, published top, wheels, exact effect runs and idle visits.
  `crates/gui/src/list/virtual_list/windowed/tests/list_outputs/worklist.rs:165-191`
  forces a clamped first wheel and checks both output and the next
  frame's visits. The removed wheel mark and undrained set respectively
  violate those two assertions as recorded in
  `docs/m10/handle-worklist-handoff.md:43-50`. I inspected that evidence
  and the assertions. The temporary engine mutations were absent and
  I did not reapply them in this read-only review.
- **Lifecycle.** `hw_leaving` passed a follow change 25 ms into a 200 ms
  exit followed by revival. The fork log owns the window set, the batch
  releases the table borrow before callbacks and retains the current and
  later jobs on unwind. I found no additional blocker in the key, fling,
  reach, reveal, splice, row measurement, resize, scale, disposal or
  pass-cap paths.
- **#1128.** `hw_span` reproduced four hover layout misses with zero
  plan or handle visits across mount, open, ten rebinds and hover change
  in both modes. The fixture at `crates/gui/tests/span_measure.rs:80-176`
  has no tracked scroller. Together with the bypass control in
  `docs/m10/handle-worklist-handoff.md:122-127`, this rules out worklist
  dispatch as the source. The layout cause remains outside this review.

FAIL
