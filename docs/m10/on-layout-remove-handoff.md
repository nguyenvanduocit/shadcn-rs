# ON-LAYOUT-REMOVE round 1

The port stopped on two plain-scroller contracts on master after 290cfed4. Both issues are on the LIST-OUTPUTS card. The public hooks and their gate sites are still present.

| Issue | Existing caller | With the hook, plain and cold | With a tracked watcher |
| --- | --- | --- | --- |
| #1113 | The action and deck filmstrips reveal a child when its geometry becomes available. | Growing a 100 px viewport's content to 2020 px and requesting a reveal presents offset 120 in the first frame. | The first frame presents 0. The cold run reports an incremental paint mismatch in frame 2. |
| #1114 | Model Compare synchronizes the other answers when the reader wheels the leading answer. | With the leader at 200 and the other pane at 0, another wheel at the leader's end presents the other at 200. | The wheel count advances, but a watcher of the count and geometry leaves the other pane at 0, plain and cold. |

The first scenario reads the compositor's presented offset. The second drives a real scenario wheel and checks the peer's presented offset. Both passed with the original callback and failed after changing just the observation mechanism. The regression assertions are left in place for the engine owner.

`ScrollHandle::laid_out` publishes during placement, before the post-layout feedback scope opens in `Pipeline::lay_out_once`. For a wheel against an edge, `ScrollHandle::wheeled` increments a plain counter and geometry stays equal. A geometry-only subscriber therefore has no event to consume.

## Partial caller changes

- Follow Mode reads its anchor's keyed child directly from the published scroll layout, removing the copied map of child positions.
- Sticky Device Story derives the row nearest the viewport centre and updates the active step when that row changes.

## Verification

Run the following filtered command with and without `GUI_COLD_CHECK=1` to reproduce the two engine findings on macOS.

```sh
SHADCN_RS_AGENT=ON-LAYOUT-REMOVE cargo test -p gui --lib -- a_reveal_from_changed_scroll_geometry a_wheel_against_the_leading_answer
```

The two changed chatcn callers passed their filtered integration scenarios on macOS, 2/2 plain and 2/2 with `GUI_COLD_CHECK=1` using the same test binary. The scenarios were `follow_mode_releases_a_measured_anchor_when_the_viewer_scrolls` and `sticky_device_story_step_centers_its_screen`. Formatting passed on all three changed Rust files.

The workspace search still finds both public hooks and their callers. The final removal check, score measurement and scoped gate are pending the engine fixes and completion of the port.

## Merge paths

This checkpoint is blocked. The current port edits and reproduction paths are:

```text
crates/chatcn/src/collaboration/follow_mode.rs
crates/chatcn/src/marketing/sticky_device_story.rs
crates/gui/src/scroll.rs
docs/m10/on-layout-remove-handoff.md
```

contract-tests: a_reveal_from_changed_scroll_geometry_reaches_the_presented_frame, a_wheel_against_the_leading_answer_syncs_the_other_answer, follow_mode_releases_a_measured_anchor_when_the_viewer_scrolls, sticky_device_story_step_centers_its_screen
