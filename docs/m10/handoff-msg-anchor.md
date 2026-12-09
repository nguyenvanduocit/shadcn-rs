# MSG-ANCHOR round 1 handoff

## Cause and fix

SCROLL-SPACE commit `6c7ac438b0e6dfe2177ba1e4d0cf19aebb64d54d` introduced
issue 765 by changing the coordinate contract beneath scrollers.
`crates/gui/src/layout/place.rs:1055` now carries the nearest scroller
into child placement and keeps its scroll translation out of the child
offset. `FrameNode::bounds` consequently reports layout-space geometry
with ancestor scroll offsets at zero (`crates/gui/src/layout/frame.rs:711`).
The MessageScroller scenario's `built` helper still treated those
bounds as window coordinates.

On append, `Engine::apply_content_change` selects the new anchored
turn (`crates/shadcn/src/message_scroller.rs:426`). The committed scroll
translation places that turn at 64 px. Its layout-space top is 2240 px,
and the test read it before applying the −2176 px translation. The
existing LIST-COORDS unit binary built at 05:38:36 passed the exact
regression test. The SCROLL-SPACE unit binaries built at 06:52:47 and
07:44:35 both reproduced 2240 px versus 64 px.

The test helper at `crates/shadcn/src/message_scroller.rs:1265` now reads
`gui::testing::window_bounds`, which applies the committed ancestor
scroll chain (`crates/gui/src/testing.rs:18`). The original regression
assertions verify the new turn, the previous-turn peek, and the held
position as the reply grows.

## Verification

The original `SHADCN_RS_AGENT=MSG-ANCHOR cargo test -p shadcn --lib
a_new_anchored_turn_settles_with_a_peek_of_the_one_before` failed before
the edit at 2240 px versus 64 px. The same binary reproduced that
failure with `GUI_COLD_CHECK=1`.

```sh
export SHADCN_RS_AGENT=MSG-ANCHOR
cargo test -p shadcn --lib -- message_scroller::tests:: --skip a_viewport_replaced_in_one_update_keeps_the_anchor_lookup
GUI_COLD_CHECK=1 cargo test -p shadcn --lib -- message_scroller::tests:: --skip a_viewport_replaced_in_one_update_keeps_the_anchor_lookup
tools/check.sh crates/shadcn/src/message_scroller.rs
```

The anchor regression passed plain and cold, both in the commands
above and when run alone with the test binary's `--exact` filter.
Five of the seven scenarios using the geometry helper passed in each
mode. The other two reproduce the same assertions with the pre-SCROLL-SPACE
LIST-COORDS binary and are filed separately.

- Issue 769 (STY-API). At the end, growing the reply by 72 px moves its
  top from 200 px to 128 px. The test expects 200 px after growth.
- Issue 770 (LIST-COORDS). Jumping to unbuilt row 50000 places it at
  24.75 px for a 24 px margin.

`tools/check.sh` passed with exit 0 after the concurrent CMD-KEY API
snapshot was updated. Its first run failed on that snapshot difference.
