# HANDLE-WORKLIST r1 Claude review

**Verdict: PASS.** No IMPORTANT findings. Three NITs. Nothing to file as an issue.

## Marking: every change a feedback step reads marks its handle

- **Plain handle.** These all mark it:
  - placement (layout change, or attachment to a new node or window);
  - every command that ends in `moved()`;
  - the settled path of `scroll_to`;
  - `wheeled`;
  - `set_reach` when the value changes;
  - a pending reveal on the last pass.
- **Lists.** `bump` marks the handle, and `moved` always ends in `bump`. Pin changes, released rows, `fit_rows`,
  `hide_scrollbar`, `keep_plan` and `virtual_each_in` mark it too.
- **Slot numbers.** Removing a node flags the handle list for re-sorting. The order table is rebuilt in every
  publication step.
- **Unmount.** `mount_scrollers` calls `unmounted()` (`paint.rs:1562`). Commands sent after that are refused, and the
  next placement counts as an attachment.

## Repros (plain and cold, all passed; file deleted)

- `repro_hw_claude_mixed_handles_in_one_frame`, 4 seeds × 30 steps. Two lists and a scroller. The inputs are jumps,
  inserts above the anchor, appends, resizes and scrollbar toggles. Cross-list watchers command both a later sibling
  and an earlier sibling. A reveal is issued while the content grows. After each step, 3 resting frames show 0 visits.
- `repro_hw_claude_follow_resize_remount_reset`. Window resizes, an unmount followed by a remount, and a reset after a
  jump.

## Measures (release)

```
STEADY_LIST-MEASURE message_scroller_1000: owner_runs 0 handle_visits 0 list_steps 0 plan_visits 0
STEADY_LIST-MEASURE message_scroller_100000: owner_runs 0 handle_visits 0 list_steps 0 plan_visits 0
```

#1128 is not caused by this task: `span_measure.rs` has no scroll handle or list.

## NIT

1. `focus.rs` `scroll_work` (~479): draining with `Default::default()` drops the capacity. `clear()` would keep it.
2. `tools/score.py:89`: the new keys (`owner_runs`, `handle_visits`, `list_steps`, `plan_visits`) are not in `EXACT`.
   A rise shows up as a failed command instead of a named REGRESS.
3. The worklist generator only wheels and jumps on one list. The other generators do not run its idle check.

**PASS**
