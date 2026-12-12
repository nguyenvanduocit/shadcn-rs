# FOLLOW-WITHIN r2 Claude verify

**Verdict: PASS.**

## r1 IMPORTANT `restart_stream_with_reader_away`: FIXED

Plain and cold both give: `after restart: 1504`, `after append: 1504`.

`follow_while` now sets 2 px once and jumps to the end only if the pane is live when it mounts. Live transitions after that
only call `follow_end(live)`, which grants permission and does not scroll (D436). The engineer's permanent test covers
this scenario.

## NIT 1 and NIT 2 (one tolerance per scroller): FIXED

`plain_tolerance_is_independent_of_follow` passes plain and cold:

- With follow off, `set_end_tolerance(8)`, then `scroll_to_end()`, then a 5 px wheel up gives offset 895, at_end true.
- `follow_end(true)` keeps 895 and at_end true. It neither resets the tolerance nor jumps.
- Growing the content by 40 px follows it to 940.

## NIT 3 (generator): FIXED

`class61_seeded_permission_and_growth` (`tolerance.rs:326-457`) runs 16 seeds plus seeds 61 and 1122. Each seed runs on
a virtual list and on a plain scroller. The seeds cover:

- a seeded order of reader journeys, with batched steps reversed on odd seeds;
- enable and disable with the reader away;
- a setter and growth in one update;
- DPR 0.75, 1.5 and 2;
- a 100,000-row list;
- end-space edits.

Its own model judges the presented top, at_end, the stick and the observer counts. All four class-61 tests pass plain
and cold.

**PASS**
