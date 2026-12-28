# Field follow-up on Cove, second window

T-447 · 28 December 2026 · source inspected at 6939273f · follows [the first report](field-followup-2026-12-26.md)

## Population and method

Datadog indexed logs, 2026-12-26 13:34 UTC to 2026-12-28 03:50 UTC (38 hours), read with `pup --read-only --storage
indexes`. Query: `source:gui (service:cove OR service:diskcleaner) -simulator:true`. All session, window, incident and
log records of the window were downloaded; frame records only for the iPhone sessions and for one half hour of one Mac
session. The old period was downloaded again without frame blobs, so both periods are counted by one rule: debug
sessions left out, repeated deliveries counted once (a window by session and index, an incident by session, signature,
frame and time).

Limits that apply to everything below:

* It is one person's use: 10 Mac sessions and 12 iPhone sessions with windows. Disk Cleaner sent nothing.
* The index now begins at 2026-12-15 11:12 UTC. The first days of the old period have expired, so the old counts here
  are lower than the published ones.
* An hour is an hour of 10-second windows that had something to report, not an hour of use.
* The sender keeps one performance incident per signature per session minute, and the field recorder writes the first of
  each kind per run. Rates compare exposure. They are not shares of slow frames.
* Two Mac sessions reached the daily cap and dropped 19,652 logs, so their rates are low estimates.

## Sessions with at least one observation

Every Mac session in this window is a dev-a or dev-b build; every iPhone session is a release start. The first report's
"release" meant an optimised build and included dev-a and dev-b, so its Mac row is comparable to the Mac row here.

| App and OS | Sessions | Over budget | Input latency | Remount | Waste | Scroll row work | Steady redraw |
|---|---:|---:|---:|---:|---:|---:|---:|
| Cove macOS, dev-a and dev-b | 10 | 9 | 9 | 9 | 8 | 2 | 0 |
| Cove macOS, release starts | 0 | | | | | | |
| Cove iOS, release starts | 12 | 12 | 9 | 7 | 9 | 0 | 0 |
| Disk Cleaner macOS | 0 | | | | | | |

One of the Mac and one of the iPhone sessions began before the window. One more Mac session has no start record.

## Rates per observed hour

"Since 12-23" is the fair comparison. D488 (cc8dbad2, 19 December) replaced an estimate of when a frame was shown with
the time Metal reports, on macOS. In samples of up to 1,000 windows a day, the median time from frame start to screen
reads 16 ms on 12-18, 33 ms on 12-22 and 44 to 47 ms on 12-23 and 12-25. Latency from before that change is another
measurement.

| | macOS old, 100.8 h | macOS since 12-23, 34.6 h | macOS new, 13.8 h | iOS old, 22.1 h | iOS since 12-23, 11.6 h | iOS new, 5.6 h |
|---|---:|---:|---:|---:|---:|---:|
| Input latency | 138 | 150 | 220 | 96 | 150 | 65 |
| Over budget | 238 | 353 | 161 | 178 | 250 | 117 |
| Waste | 8.7 | 8.3 | 14.4 | 19.7 | 36.8 | 18.5 |
| Remount | 17.5 | 21.8 | 17.6 | 3.9 | 6.3 | 4.3 |
| Scroll row work | 8.3 | 11.9 | 0.14 | 0.1 | 0 | 0 |
| Steady redraw | 5.4 | 0.03 | 0 | 0.4 | 0.17 | 0 |
| Multiple row roles | 2.0 | 1.1 | 0 | none sent | none sent | none sent |

The new rates are inside the old day-to-day range (macOS input latency 42 to 262 an hour by day, over budget 88 to 678).
Per frame the picture differs: over budget on macOS is 8.0 per 1,000 frames since 12-23 and 7.5 now, input latency 3.4
and 10.2, because the new sessions drew half as many frames an hour. How much was typed and clicked an hour is not
known, so neither a better nor a worse Mac latency follows. Nothing here shows that a commit changed either rate.

## By engine revision

The label `gui::COMMIT` dates from ea2adb58. Two sessions without it are unknown.

| Engine | macOS hours | iOS hours | Has ea2adb58 | Has 65f4333a and b674e35b |
|---|---:|---:|---|---|
| unknown | 1.48 | 0.67 | unknown | unknown |
| 00649b76 (from its own incident report) | 0.88 | | yes | no |
| d456d8e0 | | 2.22 | yes | no |
| eab2f039 | 3.82 | 1.05 | yes | no |
| 25793bcf | 1.08 | 0.26 | yes | no |
| b674e35b | 6.40 | 1.37 | yes | yes |
| 6939273f | 0.17 | | yes | yes |

* **Layout feedback naming Select:** none in 12.4 Mac hours with ea2adb58. The old reports named Select in 189 of 355
  distinct entries. Reports are grouped by the build that wrote them.
* **Layout feedback naming MessageScroller:** still there, on 00649b76, eab2f039, 25793bcf, b674e35b and 6939273f. Five
  runs that ended with a count hold 825 more frames at the four-pass limit, 697 of them in one 6.3-hour run on b674e35b,
  about 111 an hour. No other site is named. This is #1244, and it is not only at opening: that run's first came after 13
  minutes.
* **`multiple-row-roles`:** none in 12.4 Mac hours with ea2adb58, against 38 in 34.6 hours since 12-23, in 22 of 41
  sessions. Nothing can be said for the iPhone (see "New").
* **A TextField shown by two fields:** the data cannot show it. The check is a `debug_assert!`
  (`crates/gui/src/layout/field.rs`) and every session here is a release build.
* **`scroll-row-work`:** two, both on eab2f039, in 3.8 hours. None in 7.7 Mac hours on 25793bcf and later. It cannot be
  credited to these commits: the last one before them was on 12-25 at 13 UTC, more than a day before ea2adb58.
* **`steady-redraw`:** none in 13.8 Mac and 5.6 iPhone hours. There were three in the 46 hours before, so none was to be
  expected.

## Why so many input-latency and over-budget records

They are not one session, one build or one busy hour. The longest session has 45% of the Mac hours and 51% of the Mac
latency records. Its build has 9,703 records because it ran for 6.3 hours.

* **The busy Mac** shows in the cost of one timed operation: 33 to 108 µs from 03:00 to 05:59 UTC on 12-27, against 14 to
  25 in most other hours. It explains one hour of over budget: 05 UTC had 407 on the Mac, 438 an hour, against 153 an hour outside
  02:00 to 05:59. It does not explain latency, which was lower in those hours (62 an hour against 255).
* **The threshold sits on the normal path.** An input counts as late after 50 ms at 60 Hz. In the decoded half hour, frames
  with under 8 ms of work in each stage took two to three refreshes to reach the screen in 81% of cases (33 to 50 ms).
  An input that waits a few milliseconds for its frame is then late, whatever the app does. 66% of the late frames in
  the window carry the `compositor` label. This is the part of #1232 to look at first.
* **Some of it is false (#1246).** An input that draws nothing is kept and charged to the next frame. In that half hour
  75 of 636 late frames had no input among their causes, and in all 70 delays over 200 ms more than half of the time
  passed before the frame began. Two of them are 557 and 554 ms, with a timer as their cause, as a blinking caret would
  give. In the five longest Mac sessions 259 of the 666 captured delays over 200 ms have no input cause.
* **Long `timers_mail` time (#930).** Of the page windows whose longest UI time is 50 ms or more, `timers_mail` is the
  longest phase in 186 of 279 on the iPhone and 529 of 1,352 on the Mac. It reaches 4,295 ms, the most the field holds.
  In frames of 100 to 390 ms the operations timed inside add up to a few milliseconds, and in the iPhone session
  sampled 87 of 89 such frames have a shown time within 65 ms of their start (median 43 ms, an estimate on iOS). Whether the UI thread was busy or the time was only gathered
  cannot be told from this.

No delay here is shown to make the app unusable. The longest stalls the recorder wrote are 1,262 and 704 ms, both in the
busy hours, and 436 ms of layout on b674e35b at 03:30 UTC on 12-28, outside them
(`AwAAAaK6stZYyLDSoQAAABhBYUs2c3RwZ0FBQm9VTUh3NGVLSGtBQUEAAAAkMDFhMmJhYzEtZmYxOC00NTU2LTkxODctYjMyYTA4MmNhNjBkAAAAIQ`).

## New

* **A real iPhone sends nothing from the field recorder (#1245).** No hang, abort, layout-feedback or row-role record has
  come from one in the whole index (140 Cove sessions marked as a device, 22 more without the mark, 8,135 incidents, all
  `perf`), while iPhone Simulators running Cove sent 611. The iPhones drew 585 frames with 50 ms or more of UI time in
  this window. `data_directory` in `crates/gui-telemetry/src/lib.rs` has no case for iOS and
  takes `$HOME/.local/share`. A device does not let an app write at the top of its container; the Simulator does. The
  spool then works from memory, which is why the performance records arrive. Read in the code and in the data, not run on
  a device. A crash on an iPhone leaves no trace, and the first report's zero for iOS correctness faults meant nothing.
* **TLS panic, not ours, gone.** 112 `panic` records at `rustls … crypto/mod.rs:251`: 62 on macOS `d90c6bbb`, 50 on iOS
  `39bc1dfc`. Cove's T-222 has the cause and the fix; none since build `3386c534`. First:
  `AwAAAaK0we_NWTs93AAAABhBYUswd2lqYkFBQ2tvZldCTk5JdWhBQUEAAAAkMTFhMmI0Y2ItZjFmYS00MGU3LThlNzUtNTE2ODAxNTI1YzlmAAAAGA`.
* **Aborts:** five on macOS, 0.4 an hour against 1.1 since 12-23. Three are runs that logged a SIGTERM as the app was
  replaced (#130). Two have no cause on record: builds `e81a119b` (27bdb8a0) and `16f31b7a` (b674e35b), whose runs sent
  nothing else. Example:
  `AwAAAaK6tMaSyNzsagAAABhBYUs2dE13WUFBQ1N2NlJvRVZqb3VnQUkAAAAkMDFhMmJhYzEtZmYxOC00NTU2LTkxODctYjMyYTA4MmNhNjBkAAAAGg`.
* **No panic or fault of the toolkit** and no incident kind that the index did not hold before. 34 hangs on macOS, 2.5 an
  hour against 6.7 since 12-23.
* **Other error logs** are Cove's network code. Cove also logged `undecodable server message` four times on 12-27 (build
  `3386c534`), its own matter.

## The iPhone and a stale picture (#1243)

The data cannot show it. All 208,690 presents of the 12 iPhone sessions carry a shown time, but on iOS that time comes
from the next drawable or a prediction (6,833 are marked as estimates), never from the display. A present that was lost
looks the same as one that was shown.

## The docs app

All 1,021 `service:shadcn` records are Simulator runs of the lost-present work, in 66 short sessions, with no panic and no correctness
fault; their 59 aborts fit a script that ends each run.

## Next time

Look for `report_folder` in the `session` records of iPhones: `ok` from a build that has the fix of #1245, else the kind
of error; without it the build is older. Then look for the first recorder record from a real iPhone. Until then no iOS count of hangs, aborts or
layout faults means anything. Compare latency only after #1246, and only with builds that have D488.
