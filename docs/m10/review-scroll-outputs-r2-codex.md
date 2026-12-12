# SCROLL-OUTPUTS r2 · Codex verification

Verified the six r1 findings and #1101 on macOS at `e727091c` with the uncommitted r2 changes. All results below were the same plain and with `GUI_COLD_CHECK=1`.

| r1 case | Result | Evidence |
| --- | --- | --- |
| 1 · `poc_reveal_after_overshoot` | FIXED | The newer keyed reveal wins at 0 px after growth. |
| 2 · `poc_reveal_command` | FIXED | The effect ran once and the reader kept the 60 px scroll. |
| 3 · `poc_append_then_reveal` | FIXED | The same frame reached 101 rows, top 1,920 px and first visible row 96. |
| 4 · `poc_list_fourth` | CHANGED | Pass four placed 40 px rows while the publication stayed at 20. The first deferred sample reported 40 for both the row and height tree, top 120 and anchor row 3. |
| 5 · `poc_fourth_binding` | CHANGED | At the cap A presented 80 and published 60. B laid out a maximum of 260 and still published 240. Next frame A published 80 and B reached 280. Cold matched. |
| 6 · `poc_fourth_reset` | CHANGED | Reset ran once on the deferred 80 px publication. Both the presentation and published offset remained at 80. The pending-jump test also preserved the request and generation. Cold matched. |
| #1101 · `poc_unread` | FIXED | The correction required two passes with and without the unread write. |

**CHANGED** means D432 supersedes the original assertion. The unchanged r1 probes passed four of seven in each mode. Cases 4–6 failed only their superseded assertions. I then checked the same three fixtures with D432 expectations through the next frame. All three passed in both modes. All eight filtered permanent tests passed in each mode.

**Correction to r1 finding 4.** I used the first row's local y of −60 as its screen position. Its window y is −120 after the presented 60 px scroll. Row 3 spans the viewport top. The permanent test checks the live anchor against window bounds before the next frame and compares the first deferred sample against those boxes (`feedback.rs:255–280`).

## Architecture checks

- **D431.** `crates/gui/src/reactive/runtime.rs:895–939,3172–3216` suspends dependency collection while preserving the allocation owner. The debug guard compares the original subscriber's dependency tail on exit and reports `scroll-command-subscription` with the command name if it changed. I verified the fault branch by inspection. The repro confirmed a single effect run. I did not inject a broken command. The reveal path reads current extents, position and viewport through private state (`crates/gui/src/list/virtual_list.rs:2752–2821`). Select delegates inset reveals and steps to GUI (`crates/primitives/src/select.rs:804–808,984–996`). Feedback uses requests and actual work marks for another pass. The writer log is diagnostic (`crates/gui/src/app.rs:1158–1197`).
- **D432.** The handle keeps one generation-bearing request with an optional Offset, Reveal or End. Edge speculation belongs to Offset. Reset clears geometry while retaining the applied position and request (`crates/gui/src/scroll.rs:304–360,620–630,692–708,961–966`). The cap queues handle, list and thumb publications, retains the measured anchor and records rewindow work (`scroll.rs:1387–1403`, `list/virtual_list.rs:1744–1757,3311–3319,3335–3366,3440–3455`). The pipeline schedules a frame and drains the queue in feedback before its first placement (`app.rs:1117–1130,1161–1164,1211–1215`).

## Runs

I used the GUI source embedded in the r1 report for the original run, then adjusted only the three cap checks for D432. I removed the temporary repro file. The permanent tests are in `crates/gui/src/list/virtual_list/windowed/tests/list_outputs/feedback.rs`. Each command also ran with `GUI_COLD_CHECK=1`.

```sh
export SHADCN_RS_AGENT=SCROLL-OUTPUTS
cargo test -p gui --features testing --test poc_scroll_outputs_codex poc_ -- --test-threads=1 --nocapture
cargo test -p gui --features testing --lib -- class59_poc_reveal_after_overshoot class60_poc_reveal_command class60_poc_append_then_reveal class2_poc_list_fourth class2_poc_fourth_binding class2_poc_fourth_reset class2_poc_unread class59_reset_keeps_the_pending_offset_and_generation --test-threads=1 --nocapture
cargo test -p gui --features testing --test poc_scroll_outputs_codex -- poc_fourth_binding poc_fourth_reset poc_list_fourth --test-threads=1 --nocapture
```

PASS
