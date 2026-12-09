# MessageScroller end jumps and measured alignment

D192 (`docs/decisions.tsv:193`) opens on measured content and preserves the
free reader's place. The shadcn React controller defaults `autoScroll` to
false (`references/shadcn-ui/packages/react/src/message-scroller/use-message-scroller-controller.ts:58`).
Its end command uses the measured maximum and enters `following-bottom` only
when `autoScroll` is enabled
(`references/shadcn-ui/packages/react/src/message-scroller/use-message-scroller-commands.ts:156–173`).
While following, resize runs the end command again. An explicit gesture
releases follow (controller lines 581–585 and 716–725). Chatcn's hook notes
use `auto_scroll(true)` for that contract (`crates/chatcn/src/hooks/mod.rs:6–7`).

The [use-stick-to-bottom README](https://github.com/stackblitz-labs/use-stick-to-bottom#features)
describes resize-driven bottom tracking cancellable by scrolling up. Its
[issue 10](https://github.com/stackblitz-labs/use-stick-to-bottom/issues/10)
shows why delayed initialization can visibly animate from the wrong place.
The native jump must settle against the measured tail in its opening frame.

`refx peers` pointed to Xilem and GPUI. Xilem preserves an anchor-relative
offset through measurement and clamps the resulting position to its extent
(`references/xilem/masonry/src/widgets/virtual_scroll.rs:709–747`). GPUI's
end sentinel intentionally remains at the end of a growing last row
(`references/zed/crates/gpui/src/elements/list.rs:585–597`), and persistent
tail following has a separate mode (`list.rs:600–616`). This workspace's
`ListState::scroll_to_end` contract makes continuous growth tracking
conditional on `follow_tail`. The list must release its temporary end hold
as soon as the jump reaches the measured end, while retaining the exact
settled position and current scroll generation. The transition is constant
work at any list length. The seeded window test observes committed row
geometry against separate viewport and data arithmetic (failure classes 9,
11 and 13).

For a distant message jump, D254 keeps scroll-offset writes with the list
owner and uses a row-relative anchor. D266/D270 let row boxes and the
viewport share a local band. ADR-0020 floors the applied scroll translation
to whole device pixels and retains the unrounded offset. The two quantities
can be verified independently from a row box in the committed frame and
its scroller's offset. A logical misalignment after the rows are measured
would call for a list fix. A difference equal to the fractional offset
discarded by the transform follows the existing snapping rule.
