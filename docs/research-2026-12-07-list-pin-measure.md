# Pinned row measurement (issue 666)

Item-aligned Select needs the measured height and prefix offset of a custom
option before scrolling to it, even at row 9,000. The GUI list owns both the
extent cache and the scroll anchor. The layout pass must record the pinned
child's height before notifying its owner, with work bounded by the pins.

- Flutter parks kept-alive children in a separate bucket and retrieves them
  when their slot is needed again
  (`references/flutter/packages/flutter/lib/src/rendering/sliver_multi_box_adaptor.dart:355-381`).
  SliverList lays out its live child chain
  (`references/flutter/packages/flutter/lib/src/rendering/sliver_list.dart:205-254`).
  It dead-reckons across unavailable extents
  and can issue a scroll correction when offsets disagree
  (`sliver_list.dart:21-27,137-158`). Retaining identity in that bucket
  cannot supply a current height before reveal.
- GPUI Component can lay out a chosen item independently with
  `layout_as_root` (`references/gpui-component/crates/component/src/list/list.rs:525-546`).
  Its regression covers filtering away the requested item and restoring it
  (`list.rs:1075-1129`). The resulting sample is used for all item heights
  (`references/gpui-component/crates/component/src/list/cache.rs:195-218`),
  which cannot represent one option with a custom height.

Our pins already participate in layout. Record their existing geometry
through the same extent update as window rows and keep anchor selection
on the scrolling children. A pin-to-window transition that changes height
at the same width, or stale measurements after a splice, would require
revisiting the row-to-child mapping.

The resize repro found a second boundary. An out-of-flow child's box can
change while the scroll container's own layout stays valid. ADR-0042
describes the same split for overflow. Blink recomputes the scrollable
overflow on a layout cache hit when a child marked it dirty
(`references/chromium/third_party/blink/renderer/core/layout/layout_box_hot.cc:470-490`).
Taffy's unreachable-box fixture shows why the scroll range can stay the
same even though the absolute child's geometry matters
(`references/taffy/tests/hand_written/scrollable_overflow.rs:127-170`).
In GUI, placement owns the scroll snapshot. Refresh it when an immediate
child's layout moves, using the existing calculation and leaving
the layout algorithm cached.
