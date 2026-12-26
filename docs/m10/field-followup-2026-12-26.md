# Field follow-up on Cove and Disk Cleaner

T-447 · 26 December 2026 · source inspected at 9bd38caf plus the T-447 changes

## Population and method

Datadog indexed logs, 2026-12-12 13:34 UTC through 2026-12-26 13:34 UTC.
The query was `source:gui (service:cove OR service:diskcleaner) -simulator:true`.
Use `pup logs search` with `--read-only --storage indexes` and cursor pagination for
`@kind:session`. Intersect the distinct session IDs with `@kind:window` using
`pup logs aggregate` grouped by `@session_id`. Repeat that intersection per
`@incident.detector`. Restrict Cove to release starts. Include both Disk Cleaner
starts with windows. Each cell counts sessions containing at least one observation.
Several columns can count the same session.

| App and OS | Sessions | Over budget | Input latency | Remount | Waste | Scroll row work | Steady redraw |
|---|---:|---:|---:|---:|---:|---:|---:|
| Cove macOS | 199 | 184 | 175 | 113 | 119 | 61 | 39 |
| Cove iOS | 120 | 88 | 79 | 29 | 32 | 1 | 6 |
| Disk Cleaner macOS | 2 | 2 | 2 | 0 | 0 | 1 | 0 |

The table measures exposure among observed sessions. A session may span many
windows. Missing uploads, sampling and session length all affect detection.
Two Disk Cleaner sessions give little evidence about prevalence. No estimate
of affected people or of the percentage of slow frames follows from this table.

## Correctness

For saved field incidents across builds, collapse redeliveries by original
report, `at_ms` and incident signature. Group writer sites by original frame.
Delivery can take place in a later session. Keep these counts separate from
the release session table.

* **Layout feedback.** Cove had 276 entries across 255 frames in 164 reports.
  Select appeared on 151 frames, MessageScroller on 124 and both on 21.
  Both Disk Cleaner frames named Select and ScrollArea. The four-pass limit in
  `crates/gui/src/app.rs` reports writers accumulated by `LayoutFeedback` in
  `crates/gui/src/reactive/runtime.rs`. An earlier observer can be listed even
  when a different write kept layout dirty. The message scroller watches the
  measured viewport, wheel generation and stick mode to follow growing replies.
  Suppressing that observer would risk moving a reader who scrolled away.
* **Select.** The popper used to insert buttons into the column after the
  reveal. On a 1,000-option list, typing z left the text of option 900 at
  y=321..341 with a viewport ending at 323 (#1217). The primitive now derives
  button visibility directly from the view. Both placements use overlays and
  the keyboard reveal considers their measured bounds. The existing typeahead
  tests cover both directions, arrows and page keys. This removes one writer
  and fixes the clipped match. Other causes of reaching the pass limit remain
  possible. Keep the limit and the diagnostic.
* **Nested lists.** 148 of 161 source reports of `multiple-row-roles` involved
  Cove turns, the other 13 older Chatcn content. In
  `crates/gui/src/layout/write.rs` the first matching role in each subtree can
  take the row position. Two nested items previously competed for it. The
  accessibility tree exposed one item in the failing fixture. The turn now owns
  its position, leaving both child items intact. The regression test reads
  three ListItems and a single virtual rank of zero.
* **Remount.** In the latest 40 Cove alerts, 189 of 194 operations were attributed
  to Scroll and five to Signal. The detector in
  `crates/gui/src/profile/wire/detectors.rs` matches a removed site and namespace
  against a new mount in the frame. `Rows::take_retired` in
  `crates/gui/src/component/control.rs` recovers the logical place by key and
  occurrence. A different row entering the window alone cannot explain that
  match. The alert cannot say what local state was lost. Cove keys the turn
  by its own key, then keys individual parts by how they are drawn inside
  `parts_view`. A nested mount can occur while the turn itself survives.
  A row that stays in view must keep its state. In
  `crates/shadcn/tests/field_page.rs` a reader opens turn 94
  in 100 turns, then scrolls four times. Each time the row moves and remains
  open. Existing streaming, history and replacement cases also exercise the
  reader's position. This does not reproduce every keyed branch in Cove's
  `crates/cove/src/chat.rs`. A trace showing a visible turn reset would reopen
  the identity investigation.

## Cross-checking the alerts

For each detector take 40 recent Cove logs across builds. Read the last frame
of the incident blob with `tools/field_profile.py` (`blob_in`, `decode_frames`).
Count each operation by its entry count. Match numeric site IDs only to site
dictionaries in the same session. The latest 40 input alerts and the latest
40 budget alerts each cover just one session. To reduce that bias, repeat the
query with one observation per session. Repeatedly exclude previously seen
session IDs, up to seven batches of 85 and 30 distinct sessions per detector.
The two samples can overlap. Neither sample estimates general latency.

| Signal | Observed in the one-per-session sample | What to check |
|---|---|---|
| Remount | 30 sessions, 117 Scroll, 7 Signal and 1 Mail out of 125 operations | Check a visible keyed turn across branch changes separately from a row leaving the window. |
| Input latency | 12 sessions, 2 gesture reports and 10 delayed frames with 8 compositor and 2 GPU labels | Separate the gesture percentile from click, key and text presentation. The latter use a threshold of max(50 ms, 3 intervals). |
| Over budget | 17 sessions, 7 GPU, 4 UI CPU and 6 without a jank label | Check the individual work stages. Three app misses within a second or one qualifying stage of at least 50 ms can trigger this. |
| Scroll row work | 30 sessions, all 34 resident Scroll operations were Record, no remounts | Trace the recorded row subtree. Entries on new rows and property moves are excluded from the detector. |
| Steady redraw | 30 sessions, 19 record only, 6 layout only, 5 both | Establish whether the frame was genuinely idle. Every frame had zero cause bits. Individual operations can still carry a cause. |
| Waste | 30 sessions, unchanged results for 4,489/5,568 recordings, 1,212/2,307 layouts, 327/513 bindings and 1/46 shaping operations | Start with recording. Counts alone cannot identify which component consumed the most time. |

In the recent batch of 40 input alerts, the 35 individual delays ranged from
52 to 885 ms, with a middle observation of 87 ms. The other five were gestures.
The separate 40 over-budget alerts carried 22 GPU, 15 UI CPU and 3 render CPU
labels. The field recorder also emits a `hang` when build, layout and paint
together exceed 50 ms. Among 619 deduplicated Cove hang frames, the largest
stage was layout in 369, build in 192 and paint in 58. Disk Cleaner had 3, 8
and 1 respectively. A slow frame alone gives no evidence of a process crash.

The 40 recent scroll triggers came from two sessions. Each had one resident
Scroll Record. Of 32 resolved sites, all sat under the message scroller and
22 paths ended in two keyed and two redraw scopes. Eight sites were unresolved.
The detector requires three consecutive frames of scroll work, allowing the
scrollbar animation. The latest 40 steady-redraw triggers contained operations
attributed to Mail, Timer and Scroll despite having no frame cause. The waste
detector counts at least 64 unchanged operations and at least half of outcomes
unchanged, repeated within a second. See `crates/gui/src/profile/detect.rs`.
The four performance investigations are tracked in [PERF-1](../../.kanban/tasks/T-444-perf-1.md)
as #1232–1235 for 1.0.0 under D475. The alerts remain enabled.

## Verification and field follow-up

* `gui::COMMIT` supplies both the local header and the session label. The
  release docs executable contained the full SHA for 9bd38caf. The loopback
  intake test checked the version and revision sent in a session. A dirty
  checkout identifies the base commit. Archives can supply `GUI_COMMIT`.
* A provider with no named route claims its static site under D315.
  The frame consumer sees a stable site across scrolling, then the explicit
  route when set. A static site groups conversations and contains no thread
  title. Other custom screens still need a route for fine-grained attribution.
* On macOS the focused keyboard, alignment, large list, nested role, streaming,
  history, reader, row replacement and field tests passed with the cold check.
  A second focused run with diagnostics visible covered keyboard reveal in
  both placements, opening over a scroll button, dynamic and regrouped options,
  streaming and history. All seven passed without a post-layout writer warning.
  The Vega verdict for `select message-scroller` judged all 14 demos with zero
  FAILs. All three closed Select demos scored 100. The open timezone menu
  was inspected separately. The command exited 1 for PreviousContext at
  64.4 against 69.5. [Issue #464](../../.kanban/tasks/T-413-scrollbar-gutter.md)
  recorded the identical discrepancy before this work. The comparison image
  shows the measured end versus the placeholder offset described in D192.
  No floor or exception changed.

After the next app builds, join incident and session records on session ID,
restrict to a known engine SHA and compare per OS over equal observation
windows. Check for a nonempty chat site, nested-role faults, remaining layout
writers and visible state resets. Keep pre-upgrade reports delivered by later
sessions separate. No application rollout or reduction in field incidents
has been verified here.
