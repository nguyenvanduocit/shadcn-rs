# LIST-GROUP: grouped virtual rows sit inside their AccessKit group (issue 697, D278)

Architect, 2026-12-09. Lane: **engine** (list window + accessibility contract). Canonical for task LIST-GROUP.
Decision row: **D278**. Builds on D253 (SELECT-WINDOW), D266/D270 (LIST-COORDS), D267/D271/D273 (budgets),
ADR-0021 (send only what changed), ADR-0048 (boxes under a scroller stay in its content space).

## Goal, invariant, owner, workload

- **User-visible goal.** A screen reader in a windowed, grouped listbox (Select with "Fruit", "Vegetables", ...)
  hears an option as a member of its group ("Apple, Fruit group, 1 of 10 000"), whether or not the group's heading
  is scrolled into view. Today the option resolves `described_by` to a visually hidden copy of the heading
  (`crates/shadcn/src/select.rs:979-992`), and the AccessKit group node holds only its heading
  (`select.rs:395-404`: the heading row itself is `role=group`). Radix/reka contains the options in the group
  (`references/reka-ui/packages/core/src/Select/SelectGroup.vue:24-31`).
- **Invariant (owner: gui `list` + `access`).** For every built row r of a virtual list whose data says it belongs
  to group G: r's AccessKit parent is G's group node; G's node exists iff at least one row of G is built; G's first
  child is G's heading row, which is built whenever any member is; G's name is the heading's rendered text; options
  keep listbox-wide `position_in_set`/`size_of_set` from `ListRows::item_position`/`item_count`.
- **Workload.** 1 000 000 rows in groups of 3 and of 100 (10 000 to 333 333 groups), windows of 5/50/500 rows,
  scroll-through, jumps, data splices; Select at 10 000 options in 3 groups.
- **What would change the decision.** A sticky heading feature (group bounds and transforms must be re-checked),
  field data showing heading bodies expensive to keep pinned, nested groups (tree semantics), AccessKit computing set
  sizes itself (AccessKit #9, `accesskit_consumer/src/node.rs:647-655` TODO).

## Peer research (the research note for this task)

| Peer | What it does | Where it breaks / what we take |
|---|---|---|
| Chromium | `ComputeSetSizePosInSetAndCacheHelper` takes `posinset = max(count+1, aria-posinset)`, `setsize = max(count, attr)` (`references/chromium/ui/accessibility/ax_tree.cc:2960-3034`), so explicit positions survive virtualization. In a listbox a `group` is transparent for numbering and has no set size: `SetSizePosInSetGroup` (`ax_tree_unittest.cc:4515-4594`), `SetSizePostInSetListBoxOptionWithGroup` (`:4478-4513`). | We number options across the listbox, not per group. The issue text's "set positions per group" is rejected: it would diverge from React-in-Chrome, our verdict reference (D185). |
| AccessKit | `size_of_set` lives on the container; adapters read it through `size_of_set_from_container`, which walks filtered parents up to the first node with one (`references/accesskit/accesskit_consumer/src/node.rs:633-645`, used by `adapters/windows/src/node.rs:688-692`, `adapters/atspi-common/src/node.rs:399-402`). A name comes from `label` or from `labelled_by` targets' label/value (`accesskit_consumer-0.39.2/src/node.rs:760-800`). | A group node must carry **no** `size_of_set`, or it splits the set. We give the group a direct `label` (works on every adapter). Found on the way: `position_in_set` is zero-based (`accesskit/src/lib.rs:2309-2317`) and we send one-based ranks: filed as issue 756, outside this task. |
| GTK 4 | Sections come from `GtkSectionModel::get_section(position) -> [start, end)` (`references/gtk/gtk/gtksectionmodel.h:53-56`, default one section `gtksectionmodel.c:58-74`). Headers are separate tiles with role `ROW_HEADER` (`gtklistheaderwidget.c:243`), siblings of `LIST_ITEM` rows (`gtklistview.c:270-286`). | No containment in a group at all; an off-screen header leaves items with no relation to it. We take the **data shape** (an O(1) per-position answer, contiguous sections), not the flat tree. |
| Flutter | Off-screen slivers leave the semantics tree outside the cache extent (`rendering/viewport.dart:935-960`); `SliverEnsureSemantics` keeps a whole sliver in it but "does not guarantee its child sliver is laid out" and warns about wrong extents (`widgets/sliver.dart:1871-1915`); revealing off-screen items is open (flutter#166703, cited there). | Keeping the whole group in the tree is O(group); keeping only the heading is what the guarantee needs. |

Gap none of them close: a virtualized group whose node exists exactly while one of its rows is built, holds its
heading, and costs O(1) per scroll step. That is the new part; the rest (numbering, data shape) is adopted.

## Decision

### 1. Contract and API (data declares groups)

`gui::list::ListRows` (`crates/gui/src/list/virtual_list/windowed.rs:252`) gains one method:

```rust
/// The heading row of the group display row `row` belongs to, or None when it is in no group.
/// A heading returns its own index. A group is its heading and the rows after it that answer
/// the same heading; they must be contiguous. Read tracked by the window's source and the row.
fn group_heading(&self, row: u64) -> Option<u64> { None }
```

- The group's identity is its heading row's key (`key(heading)`), so a splice above keeps every group id, and
  a row moved by data from G to H keeps its key and its mount (no remount, invariant "no remount that loses state").
- `primitives::listbox::Options` (`crates/primitives/src/listbox.rs:347`) gains
  `fn heading_of_row(&self, row: usize) -> Option<usize> { None }`; `impl ListRows for Select`
  (`primitives/src/select.rs:284-298`) forwards it. shadcn's `Flat` (`shadcn/src/select.rs:741`) answers from
  `Row::Item { group }` and `Row::Label` (itself), O(1). Separators and ungrouped items answer `None`.
- Default `None` means every existing list is unchanged (no group nodes, same deltas).

### 2. Which nodes exist when the heading is out of the window

The plan (`ListState::plan`, `virtual_list.rs:2998`) **pins the heading** of every group that has a built row:
the group of `window.first` (the only window row whose heading can be above the window, since headings precede
their members) and the group of each pinned row (focus, around, active). At most `pins + 1` extra rows; zero when
the window starts at a heading or the list has no groups. The pin is an ordinary pinned slot
(`Slot::Row { pinned: true }`, absolutely placed above the viewport, `windowed.rs:373-396`), kept in data order so
`pins_before` stays right. `pin_rows` (`virtual_list.rs:1404`) and `check_pins` (`:2938`) take the heading rows
too, or the debug pin check fires. `plan`/`slots` take `&dyn ListRows` instead of `rows: u64` to read
`group_heading`.

A heading that would have unmounted on leaving the top becomes pinned instead (its slot flips to pinned, no unmount,
no setup), and unmounts when its group's last built member leaves. Scrolling up into a group from below mounts its
heading once at the crossing. No row is built for a group with no built member.

Why pin rather than synthesize a label from data: the group's name then has one source, the heading as rendered
(class 26: a second path to one judgement). It also matches Chrome on Radix, where the group always holds its label.

### 3. Rows carry their group without a new binding

`placed` (`windowed.rs:373-396`) has one binding per row today (`virtual_item_position`, `element.rs:2455`).
Replace it with one binding that writes both fields:
`virtual_row_place(move || (rows.item_position(i), rows.group_heading(i).map(|h| RowGroup { key: key(h), heading: h == i })))`,
with `i = row_of(r)` read tracked. `Semantics` gets `row_group: Option<RowGroup>` (pub(crate)). The binding reruns
only when data moves the row, as now. **`bindings` per built row do not rise.**

### 4. AccessKit tree shape

The frame stays flat: rows are children of the list column in list space (D266). Group nodes are **access-only**.
`Accessibility::relist(p)` (`access.rs:1206`) for a node whose shown children carry `row_group` collapses each
contiguous run of one group into one synthetic node:

```
ListBox (virtual-list, row_count = item_count)            -- size_of_set via rows as today
  └ GenericContainer (viewport/column, filtered by the platform)
      ├ Group "Fruit"      id = group_id(column, key(heading Fruit))
      │   ├ heading row (GenericContainer) └ Label "Fruit"
      │   ├ ListBoxOption "Apple"   position 1, size 10 000
      │   └ ListBoxOption "Banana"  position 2
      ├ Splitter (separator, ungrouped)
      └ Group "Vegetables" ...
```

- **Id:** `NodeId((3 << 62) | (1 << 61) | (hash(column published id, heading key) & ((1 << 61) - 1)))`. Domain 3 is
  never a frame id (`geometry.rs` `from_published` rejects it, so `target()` returns None and no action reaches a
  group); announcements count up from `3 << 62` and never reach bit 61. Debug builds assert no two kept nodes share
  an id (extend the existing assert in `walk`).
- **Node:** `Role::Group`; `label` = text within the heading row (`text_within`, `access.rs:2025`, the rule tabs use);
  bounds = union of its children's local boxes, in the column's space, **no transform** (ADR-0048: a scroll moves
  only the scroller's node); no `size_of_set`, no `position_in_set`, no actions; hidden/inert as its parent.
- **Options** keep `position_in_set`/`size_of_set` from `item_position`/`item_count` (unchanged path, D253).
  AccessKit's container walk passes the group (no size) and reaches the listbox, as Chromium numbers through groups.
- **Heading row:** its root declares `Role::GenericContainer` explicitly. That keeps it decorative for
  `resolve_row_roles` (`layout/write.rs:719-797`: a non-row role at the root, no position). It no longer declares
  `Role::Group`, so groups do not nest.
- **Kept state:** `Accessibility` gets `groups: HashMap<NodeId, GroupKept { parent, children, bounds, label }>`.
  It is written only inside `relist`, and emitted in the column's child order, never in map order (class 4).
  An entry is dropped in the same update in which its group leaves the column's list. `differs_from`
  (`access.rs:1409`) compares `groups` too, so the incremental-vs-whole debug check (`app.rs:627`) covers it.
- **Patch path:** a row whose `row_group` or box changed pushes its parent to `relist`. A change inside a heading row
  (its text) pushes the heading's parent to `relist` through the existing ancestor walk in `patch` (`access.rs:917-933`,
  extended next to the tab rule). The relist of the column is O(built rows), the same cost `patch_children` already
  pays to rebuild `kids` (`access.rs:1036-1043`). It runs only when the column's rows changed, never on a steady
  frame or a scroll (scroll-only logs do not relist).
- **Contiguity fault:** if the same group appears in two runs, the second run's rows stay plain children (no
  duplicate id). The debug whole-source check (`check_keys`, `windowed.rs:188-249`, same budget `KEYS_CHECKED_MAX`)
  reports `RowFault { reason: "group-not-contiguous" }` (or a heading that does not answer itself), naming the list
  and site. This also covers a fault introduced by a later edit (class 9).

### 5. Deltas when a row crosses a group boundary

| One-row step | Sent (nodes in the TreeUpdate + AccessKit removals) |
|---|---|
| Shift inside group G (heading pinned or in window) | entering row, G (children + bounds), leaving-row removal = **3**: the same count as today's ungrouped shift (D267/D271). The column is not resent. |
| Down: entering row is H's heading | H (new), H heading row (new), column (gains H), G (loses a member), leaving-row removal |
| Down: leaving row is G's last built member | removals of the leaving row, G, G's pinned heading; column (loses G); H (gains entering member); entering row |
| Up: entering row is the last member of G, heading far above | G heading row (pin, new), G (new), entering row, column, leaving-row removal, its group |
| Wheel inside the window | the scroller only: `access_sent == 1` (D273), group nodes untouched (content-space boxes) |
| Data moves row r from G to H (key kept) | r (its `row_group`), G, H, and the column if a run appears or vanishes; no remount |

All rows are O(1), independent of window size and group size. The perf-dx-lead sets the exact numbers from the
first measured run (rule of D267: equal across w5/w50/w500).

## Failure classes this touches (red first)

| Class | Test |
|---|---|
| 1 Panic part-way | `group_heading` panics for one row: that row is ungrouped (the binding keeps no stale group), the plan source panic follows the existing each-source rule, the next frame is correct and the cold check agrees. |
| 2 Re-entry | `group_heading` writes a signal and calls `ListState::set_active` while the source runs: no borrow panic, pins and groups settle in the next commit. |
| 3 Disposal | Select closes mid-shift and mid-crossing; the list is disposed while a group node is shown: no kept group survives (`groups` empty), and no update names a removed group again. |
| 4 Unordered iteration | Two seeded runs produce byte-identical `TreeUpdate` node order with groups (emission follows the column order, not `groups` map order). |
| 7 Nesting | A grouped virtual list inside a layer, inside a hidden ancestor, and a nested virtual list inside a grouped row. The inner list's groups stay its own, and projection stops at a nested `row_count` as `collect_row_roles` does. |
| 8 Identity across change | Splice rows above a group: group id unchanged. A row moves G→H with its key: same mount (setups 0), parent changes in the tree. A heading replaced by a new key: new group id, and the old id never names the new group. |
| 9 Introduced later | Contiguity broken by a later splice is reported then, not only at mount. |
| 11 Referee shares the path | The group referee below reads the AccessKit consumer tree after the deltas and the data model, never `Accessibility` internals. Each broken variant is shown caught. |
| 13 Growth | Scroll through 333 333 groups: kept groups and pinned headings never exceed pins + groups with a built row. No map grows with travel. |
| 26 Second path | The group name is the heading's rendered text. A renamed heading (bound label) renames the group in the same update; no data-side label copy exists. |
| 28 Ratchet looser than the step | Each new budget assertion is shown red with its mechanism reverted (no heading pin; group bounds not resent; group emitted every frame). |

## Tests, generator, referee

1. **Group referee (independent).** In `crates/gui/src/list/virtual_list/windowed/tests.rs` (helper shared with the
   Select test): given the data model (`group_heading`, `item_position`, labels) and an `accesskit_consumer::Tree`
   fed every delta since the first full update (the pattern of `frame_slot.rs:335-345`), assert for every option
   node in the tree:
   - its filtered parent is a `Group` whose label is the model's heading text;
   - the group's children are exactly the built rows of that group, heading first, in data order;
   - there is one group node per group with a built row, and none for any other group;
   - no group carries `size_of_set` or `position_in_set`;
   - `position_in_set` and `size_of_set_from_container` equal the model's.
   It reads only the consumer tree and the model.
   Broken variants, each shown red then removed: (a) no heading pin; (b) group bounds or children not resent on a
   member change; (c) the `row_group` binding not tracking `row_of` (stale group after a data move); (d) a group
   with `size_of_set`.
2. **Generator (list-window area).** Extend the seeded list-window generator (`run_seeded` users in
   `windowed/tests.rs`, e.g. `pin_measure_seeded_against_cold_layout` at `:2486`) with a grouped model:
   - random group sizes 0..k, including empty groups, ungrouped rows and separators;
   - edits: scroll by row and by page, both directions; `scroll_to_row` into a group's middle; resize the viewport;
   - edits: insert or remove a whole group; insert at a group boundary; move a member between groups by key;
   - edits: rename a heading; set the active row in a far group; focus a row then scroll away;
     `Accessibility::reset` (full tree).
   Each step is judged by the cold rebuild (`GUI_COLD_CHECK=1`), `differs_from`, and the group referee.
3. **Select slice (the issue's repro).** In `crates/shadcn/src/select.rs` tests, replace the `described_by`
   assertions (`:1464-1475`, `:1620-1630`) with containment. Use a 3-group Select and the 10 000-option grouped
   Select: Apple's parent is Group "Fruit" with the heading open and scrolled out, and while Home, End, PageDown
   and typeahead walk across groups. Plain and cold. Delete `describe_group`'s hidden copy and its `described_by`
   (`select.rs:979-992`); the heading row root becomes `GenericContainer`.
4. **Failure-class tests** from the table above, red before the code.

## Measure keys

New cases in the `frame_slot_measure` harness (`crates/gui/src/layout/referee/frame_slot.rs`, already listed in
`tools/measures.txt:27`), on a 1M-row grouped fixture with accessibility on, groups of 3 and of 100:

| Case | Keys | Proposed budget (perf-dx-lead decides) |
|---|---|---|
| `group_shift_in` (down/up, w5/w50/w500) | placed, access_sent, offset_writes, rebases, setups, unmounts, bindings | `access_sent == 3`; placed == the ungrouped shift's; offset_writes 0; rebases 0; bindings == ungrouped |
| `group_cross_heading_down`, `group_cross_last_down`, `group_cross_up` | same + `group_nodes` | one constant per case, equal across w5/w50/w500 and group size 3/100; `setups` at most 1 above the ungrouped shift (the pinned heading) |
| `group_wheel_visible` | placed, offset_writes, access_sent | `== (1, 1, 1)` as D273 |
| `group_scroll_through` | `group_nodes` max, kept groups after | max ≤ pins + 2; kept after == groups with a built row |
| ungrouped `shift_*` | unchanged | must not move (default `None` path) |

`group_nodes` = synthetic group nodes in the consumer tree. Select `slice_measure` `options mount` and
`select open/close` bindings must not rise vs the SELECT-WINDOW rows.

## Files

- `crates/gui/src/list/virtual_list/windowed.rs`: `ListRows::group_heading`, `slots`/`placed` take the rows, one
  place binding, `check_keys` contiguity check.
- `crates/gui/src/list/virtual_list.rs`: `plan`, `pins_for`, `pin_rows`, `check_pins` add heading pins.
- `crates/gui/src/element.rs`: `virtual_row_place`, `Semantics.row_group`, `RowGroup`.
- `crates/gui/src/access.rs`: `group_id`, `GroupKept`, projection in `relist`, emission order, `differs_from`, patch
  ancestor rule for heading text.
- `crates/gui/src/layout/write.rs`: the new `RowFault` reason; heading row stays decorative.
- `crates/gui/src/access/tests.rs`, `crates/gui/src/list/virtual_list/windowed/tests.rs`,
  `crates/gui/src/layout/referee/frame_slot.rs`: tests, generator, referee, measures.
- `crates/primitives/src/listbox.rs`, `crates/primitives/src/select.rs`: `heading_of_row`, forwarding.
- `crates/shadcn/src/select.rs`: `Flat::heading_of_row`, heading row role, delete hidden copy, tests.
- `docs/adr/0021-accessibility-sends-only-what-changed.md`: "Grouped virtual rows (D278)" paragraph (done).
- `docs/engineering.md`: update the virtualized-accessibility entry when it lands.

## Alternatives rejected

- **Layout group wrappers around windowed rows** (the issue's suggestion). A keyed `each` cannot move a row
  between parents, so a row whose group changes would remount and lose state. Every member's box would also depend
  on its wrapper. That breaks D266 integer list space and the D267 shift counts, and costs placement on every
  boundary crossing.
- **Synthesized label from data, heading not pinned.** This gives the group name a second source (class 26) and
  makes the group differ from Chrome/Radix (no label child). It saves one built row per crossing, which is not a
  named budget.
- **Per-group `position_in_set`/`size_of_set`.** This diverges from Chromium's listbox numbering and from the verdict
  reference. On AccessKit it would also need `size_of_set` on the group, which splits the container walk.
- **Keep `described_by` to a hidden copy.** That copy is a second node per option with no containment, and it is the
  shape issue 697 rejected.

## Out of scope (filed)

- Issue 756: `position_in_set` one-based vs AccessKit zero-based.
- Issue 757: Command/Combobox declare groups through `group_heading` (port lane, after this lands).
