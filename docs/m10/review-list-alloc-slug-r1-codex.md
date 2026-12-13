# LIST-ALLOC-SLUG round 1 Codex review

**FAIL. One IMPORTANT finding.**

## An empty tail splice wakes height subscribers

On a settled 100-row list, calling `list.splice(list.len(), 0, 0)` and driving one frame ran an effect subscribed only to `row_height(0)` a second time. The row stayed 20 px. Repeating such a command can therefore run application effects on every publication even though every row and offset stays the same. ADR-0054 §2.6 requires equal publications to leave their readers asleep.

`ListState::splice` calls `before_structure` unconditionally at `virtual_list.rs:2947`. That increments the revision at `outputs.rs:165`. Both cuts in `ExtentTree::splice` land at the end, the sum-tree splice performs zero edits, and there is no run at the end index to merge. The root stays identical. At `outputs.rs:374` the changed revision nevertheless triggers a height signal update. The r1 base compared the persistent roots with `ExtentTree::same`, which recognizes this case. The height signal needs to preserve equality when a structural command leaves the published tree untouched.

**Repro run.** In the existing list-output scenario tests, I used `simple(list)`, installed `counter(move || list.row_height(0))` under a scope, saved the count and height, performed the splice in `scene.act`, then called `scene.frame`. The height assertion passed. The count assertion got 2 and expected 1. The filtered `empty_tail_splice_keeps_height_reader_asleep` test exited 101 both plain and with `GUI_COLD_CHECK=1`. I removed the temporary module. The seeded generator should cover this unchanged-root case as well as its existing equal-total, changed-row case.

## Other checks

- All three seeded list-output generators passed plain and cold. The vector oracle, 100k-row reorder cancellation, equal-total row change, forced-publication referee, hidden-list, deferred-publication and allocation cases also passed in both modes. Point edits save the prior measured state, a second distinct edit or structural change freezes the prior tree, and held trees retain copy-on-write protection.
- The allocation counter encloses the edit itself. A read between edit and publication can separately allocate to reconstruct the old root. The handoff records 87 edit allocations on the original implementation and zero after the change. The separate Select budget belongs to #1134.
- Both Slug scenarios passed plain and cold. The fast-frame test checks retention after 90 ms, expiry at the deadline, and a renewed deadline on reuse. Capture checks actual grown arena bytes after two scripted seconds. The handoff supplies the base red evidence for allocations and fast frames. For capture I verified the old path by inspection only. The base ages on frame end and has no arena shrink on capture.
- The compositor includes the expiry in its receive timeout at `compositor/thread.rs:1493`. Expiry alone leaves `busy()` false, so the idle loop releases the ranges and sleeps again without layout, draw or present. Render and capture sample `gui::clock`. Range rewrites use the same GPU queue as earlier draws. Replacing a grown arena drops renderer handles after submission. The pinned wgpu-core `ActiveSubmission` retains the encoders and their tracked buffers until queue completion.
- The filtered release `steady_instr_measure` passed with 91,116 instructions at 1,000 rows and 90,463 at 100,000. Both recorded zero placements, chunks recorded and transform resolve visits. The scoped steady-list scoreboard row also records zero bindings and list steps. This run checks scaling across list sizes. It does not establish an instruction delta against the base.
