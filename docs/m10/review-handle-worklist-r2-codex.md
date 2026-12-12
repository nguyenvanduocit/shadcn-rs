# HANDLE-WORKLIST r2 · Codex verification

All three r1 IMPORTANT findings are FIXED. I reran the five r1 repros on
macOS and checked the six permanent regressions in both debug modes.
All four commands exited 0. This verdict covers the r1 findings only.

## Results

The line numbers in the last column refer to
`crates/gui/src/list/virtual_list/windowed/tests/list_outputs/worklist.rs`.
Each row uses both repro commands below. The values were identical in both modes.

| r1 | Repro | Status | Observed result | Permanent test and helper lines |
| --- | --- | --- | --- | --- |
| 1 | `hw_fit_sibling` | FIXED | The box and published height were both 60 px in the reaction frame and stayed at 60 px. | 193–220 |
| 1 | `hw_edge_request` | FIXED | B stayed at 200 px as the maximum grew to 400 px, with or without an idle frame. The optional idle frame visited zero handles. | 222–273, including `hw_edge_request_same_turn` |
| 2 | `hw_duplicate` | FIXED | The first edge wheel published 1. The next wheel published 2 and moved 20 px. | 310–340 |
| 2 | `hw_reset_after_overflow` | FIXED | Both live and published geometry were empty after reset with visible overflow. | 342–369 |
| 3 | `hw_thumb_start` | FIXED | The row 6 hold published Free on MouseDown, before any drag movement or release. | 371–411 |

## Independent r1 repros

```sh
SHADCN_RS_AGENT=HW-REVIEW cargo test -p gui --test poc_hw_r2_codex hw_ -- --nocapture --test-threads=1
GUI_COLD_CHECK=1 SHADCN_RS_AGENT=HW-REVIEW cargo test -p gui --test poc_hw_r2_codex hw_ -- --nocapture --test-threads=1
```

Both runs printed the following test output. I removed the temporary repro file afterward.

```text
running 5 tests
test hw_duplicate ... edge=1 next=2 offset=20
ok
test hw_edge_request ... idle visits=0
idle=true after_growth=200 max=400
idle=false after_growth=200 max=400
ok
test hw_fit_sibling ... box=60 published=60 idle=60
ok
test hw_reset_after_overflow ... live_empty=true published_empty=true
ok
test hw_thumb_start ... row=6 press=Free idle=Free live=Free
ok
```

Plain completed in 2.00 s and cold in 1.73 s. Each reported 5 passed, 0 failed.

## Permanent regression checks

```sh
SHADCN_RS_AGENT=HW-REVIEW cargo test -p gui --lib list_outputs::worklist::hw_ -- --nocapture --test-threads=1
GUI_COLD_CHECK=1 SHADCN_RS_AGENT=HW-REVIEW cargo test -p gui --lib list_outputs::worklist::hw_ -- --nocapture --test-threads=1
```

Both runs printed the following results.

```text
running 6 tests
test list::virtual_list::windowed::tests::list_outputs::worklist::hw_duplicate ... ok
test list::virtual_list::windowed::tests::list_outputs::worklist::hw_edge_request ... ok
test list::virtual_list::windowed::tests::list_outputs::worklist::hw_edge_request_same_turn ... ok
test list::virtual_list::windowed::tests::list_outputs::worklist::hw_fit_sibling ... ok
test list::virtual_list::windowed::tests::list_outputs::worklist::hw_reset_after_overflow ... ok
test list::virtual_list::windowed::tests::list_outputs::worklist::hw_thumb_start ... ok
```

Plain completed in 3.58 s and cold in 2.04 s. Each reported 6 passed, 0 failed,
2,397 filtered out.

## Why the tests catch the original failures

I compared the permanent assertions with my r1 failures and the engineer's
plain and cold red runs in `docs/m10/handle-worklist-handoff.md:193-213`.
The review was read-only, so I did not revert fixes or reapply mutations.

1. **Feedback scheduling.** The fit test checks both heights before an idle
   frame, catching the old 100 px result. The edge tests check placement
   and publication against 200 px after growth to a 400 px maximum, catching
   the old 400 px jump. Both sibling orders and both growth timings run.
   New marks request a pass for the settling window at
   `crates/gui/src/focus.rs:463-468` and
   `crates/gui/src/reactive/runtime.rs:3223-3231`. Feedback clamps the
   request to the shown position at `crates/gui/src/scroll.rs:845-857`.
2. **Subscription lifetime.** The duplicate test checks the first wheel
   before movement could hide the old zero. The reset test confirms that
   the scroll box is gone and rejects retained geometry after reset.
   `crates/gui/src/layout/frame.rs:1735-1756` tracks first and last
   subscriptions, and `crates/gui/src/scroll.rs:1195-1218` routes marks
   through that subscription.
3. **Row release.** The test establishes Row(6) and asserts Free on the
   stationary press frame, catching the stale Row(6) before another event
   can publish it. `crates/gui/src/list/virtual_list.rs:1911-1918` marks
   a policy change even when the offset and pins stay unchanged.

PASS
