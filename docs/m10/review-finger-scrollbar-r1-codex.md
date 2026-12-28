Three IMPORTANT findings from static review. Repros are unexecuted, per your instructions.

1. **Selection held against an edge never shows the scrollbar.** `interact/area.rs:935–949` rejects containers that cannot move through `pulls()`, returning before `scroll_by()` records them. `interact.rs:5518` has the same early exit for fields.  
   **Repro:** Start at the top of a scrollable selection area with its scrollbar hidden. Select text and drag above the top edge. The scrollbar remains hidden despite the reader pulling against the edge.

2. **An aborted commit loses the reader notification.** `app.rs:1747` drains `reader_scrolled`. Following a render-thread restart, `compositor/thread.rs:1770–1777` clears an outstanding delta commit. The subsequent full recommit restores the scroll position but cannot recover the drained notification.  
   **Repro:** Scroll once through a UI-first wheel handler, restart the renderer before it accepts that delta, then allow the full recommit without further input. The content moves without showing its scrollbar.

3. **A delayed commit can expire before its first presentation.** `compositor/mod.rs:2319` timestamps the notification with `commit.at`, the predicted presentation time, despite `apply_at()` receiving the actual acceptance time. `compositor/scroll.rs:1169` removes touches after 700 ms.  
   **Repro:** Hold a UI wheel commit for 800 ms past its predicted presentation, then apply and compose it using the live render path. The scrollbar is already expired when the new offset first appears.