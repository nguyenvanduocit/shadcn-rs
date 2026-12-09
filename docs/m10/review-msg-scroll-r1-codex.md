# MSG-SCROLL round 1 Codex review

**Verdict: FIX**

## IMPORTANT

**A repeated one-shot end jump can commit 40 px short when a layout callback resizes the viewport in the same frame.** With tail follow off, a 32-row list of 20 px rows starts at its 440 px end in a 200 px viewport. The test repeats the end command and arms a one-time resize. The list's `on_layout` callback then sets its viewport height to 160 px and returns `true` for a second pass. In that same presented frame, the viewport is 160 px high, the last row's bottom is at 200 px, and the list reports `(view_top, is_at_end) = (440.0, false)`. The measured end is 480 px. Resizing before layout or running the same callback with tail follow enabled lands correctly.

The command arms the hold via [the list's end jump](../../crates/gui/src/list/virtual_list.rs#L2510), [placement](../../crates/gui/src/list/virtual_list.rs#L2723) and [the already-held branch of `keep_at`](../../crates/gui/src/scroll.rs#L582). The first layout pass consumes `to_end` and clears the hold at [the settlement step](../../crates/gui/src/list/virtual_list.rs#L2857), before [the list owner's callback](../../crates/gui/src/list/virtual_list.rs#L2965) requests another pass. That pass sees the old numeric offset through [`ScrollHandle::wanted`](../../crates/gui/src/scroll.rs#L792). Keep the jump pending through geometry changes during its settling frame and release it before later frames can follow the tail. Add the two-pass case to the list generator alongside the existing growth-after-settlement operation.

I ran a temporary `crates/gui-pbt/tests/review_msg_scroll_repro.rs`. It used `Scenario::measuring`, a fixed 220×220 window, a 200 px wide list inside a full-size parent, and a height binding to the viewport-height signal. After settling the first jump, a single `Scenario::act` issued the repeat and either set the height signal directly or armed the list callback. `Scenario::frame` presented the next frame. The assertion combined the committed tail box via `testing::window_bounds` and public list reads.

```sh
SHADCN_RS_AGENT=MSG-SCROLL-REVIEW-CODEX cargo test -p gui-pbt --test review_msg_scroll_repro review_end_jump
SHADCN_RS_AGENT=MSG-SCROLL-REVIEW-CODEX GUI_COLD_CHECK=1 cargo test -p gui-pbt --test review_msg_scroll_repro review_end_jump
```

```text
test review_end_jump_with_resize_before_layout ... ok
test review_end_jump_with_resize_during_layout ... FAILED
test review_end_jump_with_resize_during_layout_while_following ... ok
test review_end_jump_then_wheel_away_and_back ... FAILED
assertion `left == right` failed: post_layout=true, follow=false
  left: (200.0, 440.0, false)
 right: (160.0, 480.0, true)
test result: FAILED. 2 passed; 2 failed
```

## Other checks

- The release predicate excludes persistent follow. Chatcn uses the provider's [auto-scroll option](../../crates/chatcn/src/conversation/conversation.rs#L191), as the [hooks module](../../crates/chatcn/src/hooks/mod.rs#L6) describes. MessageScroller turns wheel input into free intent, [selects follow again at the end](../../crates/shadcn/src/message_scroller.rs#L516), and [synchronizes the list](../../crates/shadcn/src/message_scroller.rs#L530). A separate public-provider repro wheeled up 80 px, back down 160 px, and grew the 120 px tail to 200 px. Its committed top stayed at 480 px with auto-scroll off and moved to 400 px with it on. Plain and cold passed.
- A direct `ListState` probe with `follow_tail(true)` throughout stayed at 440 px after wheeling away and back and growing the last row by 60 px. It expected 500 px and failed in both modes. This follows a pre-existing path outside the changed release predicate. [Wheel input clears the handle's hold](../../crates/gui/src/scroll.rs#L705), then [list settlement](../../crates/gui/src/list/virtual_list.rs#L2871) can set `pinned` at the end without taking a new plan or placing the end sentinel. The same probe with follow off held 440 px as expected. The provider repro above exercises Chatcn's path, which explicitly re-enables follow.
- The [finite alignment moves](../../crates/gui/src/list/virtual_list.rs#L3409) and [ordinary scroll offset writes](../../crates/gui/src/scroll.rs#L493) have separate paths from one-shot settlement. [`scroll_to_fraction(1.0)`](../../crates/gui/src/list/virtual_list.rs#L2521), including thumb drag and fraction-based restoration, shares the one-shot path and the same frame-lifetime concern. The release writes a single boolean and preserves generation, input carry and the exact clamp recorded by [`ScrollHandle::laid_out`](../../crates/gui/src/scroll.rs#L896). The branch runs only at the tail and emits no layout invalidation. D267's interior shift work is unaffected by inspection.
- #770 independently checks the committed logical box and the window-space result. [Layout](../../crates/gui/src/layout/place.rs#L904) and the [compositor](../../crates/gui/src/compositor/compose.rs#L503) both floor the applied translation through [`device_snapped`](../../crates/gui/src/geometry.rs#L488). [The assertion](../../crates/shadcn/src/message_scroller.rs#L1284) calculates the translation separately and checks exact logical alignment, including after the later settle. It would reject either an incorrect logical offset or a different rounding rule on the fractional fixture.
- The [new generator oracle](../../crates/gui-pbt/tests/virtual_list.rs#L197) predicts the tail's logical top must stay constant through a known height increase. It observes the committed row box and removes the snap remainder from the actual scroll state. It uses no list anchor or end-hold calculation for the expected value. The [handoff](handoff-msg-scroll.md) records a red run without the release, with the tail moving from 155.69995 px to 142 px plain and cold. I verified the passing side independently. A no-op release attempt under LLDB stalled at process launch with developer mode disabled, so the broken-variant evidence comes from the handoff.

## Verification

The separate provider repro and a two-scale version of the 100,000-message fixture ran from the temporary `crates/shadcn/tests/review_msg_scroll_wheel.rs`. Both temporary review targets were removed after the runs.

```sh
SHADCN_RS_AGENT=MSG-SCROLL-REVIEW-CODEX cargo test -p shadcn --test review_msg_scroll_wheel review_message -- --nocapture
SHADCN_RS_AGENT=MSG-SCROLL-REVIEW-CODEX GUI_COLD_CHECK=1 cargo test -p shadcn --test review_msg_scroll_wheel review_message -- --nocapture
```

```text
scale=1 layout=33422.75 offset=33398.75 applied=-33398 logical=24 window=24.75
scale=2 layout=33422.75 offset=33398.75 applied=-33398.5 logical=24 window=24.25
test result: ok. 2 passed; 0 failed
```

The deterministic one-shot growth test and the 150-case window generator each passed plain and cold. The seven focused MessageScroller tests also passed in both modes. I ran the cold MessageScroller tests from the same binary as the plain run because a concurrent tree change triggered a rebuild.

```sh
export SHADCN_RS_AGENT=MSG-SCROLL-REVIEW-CODEX
cargo test -p gui-pbt --test virtual_list a_one_shot_end_jump_releases_before_growth
GUI_COLD_CHECK=1 cargo test -p gui-pbt --test virtual_list a_one_shot_end_jump_releases_before_growth
cargo test -p gui-pbt --test virtual_list the_windowed_list_shows_its_window_edge_to_edge_and_matches_a_cold_rebuild
GUI_COLD_CHECK=1 cargo test -p gui-pbt --test virtual_list the_windowed_list_shows_its_window_edge_to_edge_and_matches_a_cold_rebuild
cargo test -p shadcn --lib -- message_scroller::tests:: --skip a_viewport_replaced_in_one_update_keeps_the_anchor_lookup
GUI_COLD_CHECK=1 "$(tools/bin/target-dir)/build/debug/build/shadcn/8231ffbee4acc319/out/shadcn-8231ffbee4acc319" \
  message_scroller::tests:: --skip a_viewport_replaced_in_one_update_keeps_the_anchor_lookup
```

```text
gui-pbt (each filter and mode): test result: ok. 1 passed; 0 failed; 3 filtered out
shadcn (both modes): test result: ok. 7 passed; 0 failed; 159 filtered out
```

## Round 2

**IMPORTANT finding FIXED.** The original repro now commits at the new end when the viewport shrinks in a layout callback. The same-frame viewport is 160 px, the committed tail bottom is 160 px, and the offset is 480 px. The permanent regression also verifies that growth in the next frame preserves the 480 px offset. The resize controls, wheel cancellation before commit, and persistent follow after wheel return passed. [End-jump settlement](../../crates/gui/src/list/virtual_list.rs#L2887) and [permanent resize regression](../../crates/gui-pbt/tests/virtual_list.rs#L267).

I recreated the four original list cases with their original fixtures and printed the result of each probe. The plain and cold runs both produced the following output.

```text
post_layout=true follow=false viewport=160 (tail bottom, offset, at end)=(160.0, 480.0, true)
post_layout=false follow=false viewport=160 (tail bottom, offset, at end)=(160.0, 480.0, true)
post_layout=true follow=true viewport=160 (tail bottom, offset, at end)=(160.0, 480.0, true)
wheel return follow=false offset after growth=440
wheel return follow=true offset after growth=500
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

**#770 verified.** The original two-scale probe reported the same logical and window positions in both modes. The companion provider probe passed for both auto-scroll settings. The focused MessageScroller suite also passed its start and end edge assertions. [Exact-edge scenario](../../crates/shadcn/src/message_scroller.rs#L1448).

```text
scale=1 layout=33422.75 offset=33398.75 applied=-33398 logical=24 window=24.75
scale=2 layout=33422.75 offset=33398.75 applied=-33398.5 logical=24 window=24.25
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

| Filter | Plain | `GUI_COLD_CHECK=1` |
| --- | --- | --- |
| Original list probes, `review_msg_scroll_repro review_end_jump` | 4 passed | 4 passed |
| Permanent list regressions, `virtual_list end_jump` | 6 passed | 6 passed |
| List generator, `the_windowed_list_shows_its_window_edge_to_edge_and_matches_a_cold_rebuild` | 1 passed, 150 configured cases | 1 passed, 150 configured cases |
| Original provider and alignment probes, `review_msg_scroll_wheel review_message` | 2 passed | 2 passed |
| `message_scroller::tests::` with the round-one viewport replacement skip | 7 passed | 7 passed |

```sh
export SHADCN_RS_AGENT=MSG-SCROLL-REVIEW-CODEX
cargo test --locked -p gui-pbt --test virtual_list end_jump
cargo test --locked -p gui-pbt --test review_msg_scroll_repro review_end_jump -- --nocapture
cargo test --locked -p shadcn --test review_msg_scroll_wheel review_message -- --nocapture
cargo test --locked -p shadcn --lib -- message_scroller::tests:: --skip a_viewport_replaced_in_one_update_keeps_the_anchor_lookup
```

I ran the cold filters and both generator runs from the test executables printed by Cargo. The permanent list executable reported `6 passed; 0 failed; 3 filtered out` for `end_jump` and `1 passed; 0 failed; 8 filtered out` for the generator in each mode.

The fresh MessageScroller library build and its retry both hit RESIZE-SYNC's `E0308` in [macOS layer pinning](../../crates/gui-display/src/macos.rs#L861). I reran the seven tests plain and cold from the handoff's round-two binary, which contains `EndJump::active` and `ScrollHandle::hold_end_y`.

```sh
task_build="$(SHADCN_RS_AGENT=MSG-SCROLL tools/bin/target-dir)"
exe="$task_build/build/debug/build/shadcn/f7f8047fb579c887/out/shadcn-f7f8047fb579c887"
env -u GUI_COLD_CHECK "$exe" message_scroller::tests:: --skip a_viewport_replaced_in_one_update_keeps_the_anchor_lookup
GUI_COLD_CHECK=1 "$exe" message_scroller::tests:: --skip a_viewport_replaced_in_one_update_keeps_the_anchor_lookup
```

```text
test message_scroller::tests::a_message_never_built_lands_exactly_at_its_edge ... ok
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 159 filtered out
```

Both temporary review targets were removed after testing.
