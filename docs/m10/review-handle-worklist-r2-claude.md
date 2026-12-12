# HANDLE-WORKLIST r2 verify (Claude)

Reviewer: Claude subagent a9245fda2387c467c. Saved by the orchestrator, because the reviewer is read-only.

**Verdict: PASS.** All three r1 NITs are FIXED, and all three Codex IMPORTANT fixes are FIXED at the root.

Tests run:

`SHADCN_RS_AGENT=HANDLE-WORKLIST cargo test -q --locked -p gui --lib -- hw_ worklist`

| Run | Result | Time |
|---|---|---|
| Plain | 17 passed, 0 failed | 13.58 s |
| `GUI_COLD_CHECK=1` | 17 passed, 0 failed | 11.83 s |

## r1 NITs

1. **Drain uses `clear()`: FIXED.** `crates/gui/src/focus.rs:483` now calls `w.scroll_work.clear()`, so the set keeps its allocation.
2. **The four counts are exact keys: FIXED.** `tools/score.py:89-92`: `EXACT` includes `owner_runs`, `handle_visits`, `list_steps` and `plan_visits`.
3. **Idle check in the broader generators: FIXED.** These assert 0 handle visits on an idle frame after every step:
   - `windowed/tests.rs`: resize, splice and pin-resize steps;
   - `list_outputs.rs` and `tolerance.rs`: each labelled step, edit and journey step.

## Codex IMPORTANT fixes

1. **A feedback mark makes the frame busy: FIXED, at the root.**
   - `focus.rs:463-468`: `mark_scroll` calls `LayoutFeedback::requested(window)` on every new insert.
   - `reactive/runtime.rs`: `FeedbackPass` records the window it is settling.
   - `app.rs`: the busy decision reads `has_request`, and at the pass cap the next frame is woken.
   - Tests:
     - `hw_fit_sibling`, `hw_edge_request` and `hw_edge_request_same_turn`, each in both sibling orders;
     - `class2_hw_last_pass_reveal_wakes_the_next_frame_without_a_publication`.
2. **Eligibility follows the subscription: FIXED, at the root.**
   - `layout/frame.rs`: `order_subscriptions(live)` subscribes on the handle's first slot and unsubscribes when its last slot goes.
   - `scroll.rs:1195-1218`: `mark_feedback` reads `s.subscription`.
   - A detached layout never changes the subscription.
   - Tests: `hw_duplicate` and `hw_reset_after_overflow`.
3. **A thumb press that releases a Row hold marks the handle: FIXED, at the root.**
   - `virtual_list.rs`: `poke` compares the stick before and after the write and calls `mark_feedback` when it changes.
   - `show_thumb` (`virtual_list.rs:3658`) writes through `poke`.
   - Test: `hw_thumb_start`.
