# MSG-SCROLL round 1 handoff

## 769 · Opening at the measured end

`MessageScrollerProps` defaults to `auto_scroll: false`
(`crates/shadcn/src/message_scroller.rs:166–173`). The original fixture used
that default. `Engine::scroll_to_end` at `message_scroller.rs:652–668`
selects `FreeScrolling` in that case and `FollowingBottom` only when
auto-scroll is on. D192 opens at the
measured end and protects the free reader's place. The React end command
uses the same option to select mode
(`references/shadcn-ui/packages/react/src/message-scroller/use-message-scroller-commands.ts:156–173`).
React's resize handler follows only in `following-bottom` (controller
lines 581–585). Chatcn opts into this
behavior with `auto_scroll(true)` (`crates/chatcn/src/hooks/mod.rs:6–7`).
The [use-stick-to-bottom hook](https://github.com/stackblitz-labs/use-stick-to-bottom#features)
also keeps its live end pinned through resize until the reader scrolls away.

The two cases share the same initial geometry. With auto-scroll disabled,
the opening jump is complete when the reply starts at 200 px. Growing it
by 72 px should leave its top at 200 px and expose more content below.
With auto-scroll enabled, the same growth moves the top to 128 px and
keeps the reply's bottom at 600 px. The updated test checks both cases.

`ListState::scroll_to_end` set `to_end` and placed the handle at its
vertical end (`crates/gui/src/list/virtual_list.rs:2510–2517,2723–2728`).
`ScrollHandle::keep_at` can arm an end hold if the handle is already there
(`crates/gui/src/scroll.rs:582–606`). On reaching the end, the list cleared
`to_end` while leaving the handle held. The next resize then read the
sentinel through `ScrollHandle::wanted` (`scroll.rs:792–797`) and clamped
to the new end. The list now clears the vertical hold when it consumes
the one-shot request with tail follow off (`virtual_list.rs:2857–2885`,
`scroll.rs:609–613`). This retains the exact settled offset, scroll
generation and input carry. The transition changes one flag and does no
row work or additional placement, preserving D267's shift budget.

`GrowTailAfterJump` in `crates/gui-pbt/tests/virtual_list.rs:196,346–350`
repeats the end command at the settled end and grows the final row. Its
oracle compares the final row's logical top before and after growth using
the committed box and scroll transform. The deterministic case uses the
same operation as the 150-case generator and failed with the old engine
in both modes (155.69995 px moved to 142 px).

## 770 · Exact logical edge and snapped translation

D254 gives the list ownership of the row-relative anchor and of the
offset it writes. D266 and D270 give the row box and that offset a shared
coordinate band. `Engine::place` requests the edge relative to the row
(`message_scroller.rs:616–632`), and `Engine::hold_settle` keeps the
request until the row is measured (`message_scroller.rs:472–487`).
The row is 24 px from the viewport top at the committed logical offset.
`crates/gui/src/layout/place.rs:904–907` floors the scroll translation
through `crates/gui/src/geometry.rs:488–499`, following ADR-0020. At 1×,
the row's layout top is 33422.75 px and the logical offset is 33398.75 px.
The applied translation is −33398 px, so the window-space box is 24.75 px
below the viewport top. The logical subtraction is exactly 24 px after
measurement and band rebasing.

The scenario (`message_scroller.rs:1448`) now checks the actual committed
row box against the logical offset and checks the window-space box against the
whole-device-pixel floor. It verifies the start, its stability across a
later frame and a second unbuilt message aligned at the end using its own
height. The 100,000-row fixture still builds fewer than 40 rows.

## Verification

The original tests failed plain and with `GUI_COLD_CHECK=1`. Both modes
reported 128 px versus 200 px for #769 and 24.75 px versus 24 px for #770.

The seven focused MessageScroller scenarios passed plain and cold, including
the existing wheel-away, anchored turn, prepend and 100,000-row scenarios.
The cold run used the same successfully built binary because the next Cargo
invocation ran into CMD-KEY issue 775 during a concurrent edit.
The deterministic list regression and the 150-case list-window generator
each passed both plain and with `GUI_COLD_CHECK=1`.

The scoped `tools/check.sh` rerun exited 0 after the concurrent compile
and API fixes landed. Workspace type-checking, strict Clippy, formatting,
the motion referee, public API checks, doctests and scoreboard ratchets
passed.

```sh
export SHADCN_RS_AGENT=MSG-SCROLL
cargo test -p shadcn --lib -- message_scroller::tests:: --skip a_viewport_replaced_in_one_update_keeps_the_anchor_lookup
cargo test -p gui-pbt --test virtual_list a_one_shot_end_jump_releases_before_growth
cargo test -p gui-pbt --test virtual_list the_windowed_list_shows_its_window_edge_to_edge_and_matches_a_cold_rebuild
tools/check.sh crates/gui/src/list/virtual_list.rs crates/gui/src/scroll.rs \
  crates/gui-pbt/tests/virtual_list.rs crates/shadcn/src/message_scroller.rs \
  docs/research-2026-12-09-msg-scroll.md docs/m10/handoff-msg-scroll.md
```

Peer behavior and references are in `docs/research-2026-12-09-msg-scroll.md`.

## Round 2

The permanent `end_jump` cases are in `crates/gui-pbt/tests/virtual_list.rs`.
The round-one engine passed the resize-before-layout, persistent-follow
resize, and later-frame growth controls in both modes. In both modes the
one-shot jump with a resize in its layout callback produced
`(200.0, 440.0, false)` instead of `(160.0, 480.0, true)`. Returning by
wheel with tail follow enabled produced `(260.0, 440.0, false)` after
growth instead of `(200.0, 500.0, true)`.

The first pass used to consume `to_end` and clear the vertical hold
before the list owner requested another pass. The next pass read a finite
offset from `ScrollHandle::wanted` and kept the previous viewport's end.
Wheel displacement clears the scroll hold. Coming back to the end set the
list's pinned flag without also restoring that hold.

The list now records the reactive frame number when the end jump first
reaches the tail and retains it through all passes of that frame
(`crates/gui/src/list/virtual_list.rs:920–938,2887–2920`). The layout
and input paths both use the same lifetime for the vertical hold
(`crates/gui/src/scroll.rs:186–202,725–738,824–839`). In the next
layout frame, the stamp expires before choosing the window or resolving
the scroll offset. The next layout records the exact position and clears
the stale hold (`scroll.rs:935–951`). An upward wheel displacement still
cancels the pending jump and restores the reader's row-relative anchor.
A following list re-arms its persistent hold in the pass that reaches the
end again. Switching off follow releases that hold and preserves any
one-shot jump still settling in the frame (`virtual_list.rs:2162–2182`).
The transition adds no scan over rows or over scrollers.

`reactive::frame_number` is already shared by the layout passes and cold
rebuild (`crates/gui/src/reactive/mod.rs:38–45`). This approach uses that
boundary and needs no edit to the REPLAY-DOCS-owned `app.rs`.

`ResizeDuringEndJump` adds the callback resize to the list-window
generator alongside `GrowTailAfterJump`. Its committed-box oracle reads
the actual tail bottom and compares the offset to the fixture's extent
minus the requested viewport height. It also checks that growth in the
next frame preserves the placed offset. A separate regression wheels
away before a repeat jump can commit. The two temporary Codex review
targets were already absent when this round began.

### Round 2 verification

| Filter | Plain | `GUI_COLD_CHECK=1` |
| --- | --- | --- |
| `gui-pbt --test virtual_list end_jump` | 6 passed | 6 passed |
| `gui-pbt --test virtual_list the_windowed_list_shows_its_window_edge_to_edge_and_matches_a_cold_rebuild` | 150 cases passed | 150 cases passed |
| `shadcn --lib message_scroller::tests::` with the round-one viewport replacement skip | 7 passed | 7 passed |

The generator and cold scenarios ran from the same built test artifacts
after a new Cargo invocation ran into shared display dependency edits.
The locked workspace type-check later exited 0 after the manifest and
lockfile update and before the next RESIZE-SYNC window edit.

The scoped `tools/check.sh` invocation above was run twice for round 2.
The first run hit the in-progress manifest and lockfile changes (issue
791). The retry's initial stages hit RESIZE-SYNC's new `ToRender::Told`
field and resize helpers in `crates/gui/src/window.rs` (issue 794).
Later stages passed workspace type-checking, formatting, the generic-edge
scan and scoreboard ratchets. Strict all-targets Clippy hit missing
`window::ResizeScript` and private `window::ImeTarget` in
`crates/gui/src/testing.rs` (issue 795). Later strict profiles reported
large enum and error variants in `crates/gui/src/compositor/resize.rs` and
missing docs in `testing.rs`. The frame-number approach also removes the
draft engine-local queue involved in issue 786. The scoped rerun exited 1
on the RESIZE-SYNC errors.
