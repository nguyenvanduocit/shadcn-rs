# SELECT-WINDOW: the select option list goes through the gui list window (issue 271)

Architect, 2026-12-07. Lane: **port** (see 7). Canonical for task SELECT-WINDOW; follows
`design-2026-12-07-gui-gaps.md:295` (issue 271 is a port change, not an engine contract).

## What is already windowed, and what is not

The listbox family is mostly done. Only Select mounts every row.

| Family | State | Cite |
| --- | --- | --- |
| Command, shadcn Combobox | windowed: `virtual_each_in` over a flat `Row` model, filter rebuilds the flat rows | `crates/shadcn/src/command.rs:490`, `crates/primitives/src/command.rs:17,469,689` |
| Listbox | `set_virtual`, `virtual_content`, `virtual_option`: keys and typeahead run on data, `active_from` pins the highlighted row, `aria_pos_in_set(index+1, len)` | `crates/primitives/src/listbox.rs:1587-1675` |
| Tree | `Tree::virtual_list` | `crates/primitives/src/tree.rs:682` |
| **Select** | **every option is a mounted node**: `Collection<T>` of `Item` (`select.rs:162`), `keep_known` (`:990`), `boxes`/`option_heights` registries (`:162-175`), shadcn `lay.each` / `push` (`crates/shadcn/src/select.rs:600-640`) | measured 4n+5 bindings, `tools/measures.txt` slice_measure `options_mount` |

Select already implements `gui::list::ListRows` (`primitives/src/select.rs:232-247`, headings and separators
take no option index). The data half exists; the rows are not routed through it.

## Decision

Select's options become **data**, and its list is a `virtual_each_in` window. Select stops using a mounted
`Collection`. One path for every n.

### 1. Row measurement: estimated, then measured by gui

`ListState::new(estimate)` (`gui/src/list/virtual_list.rs:1202`) with the estimate the theme's option row
height (line height plus 2 x `menu_row` padding_y, from `design`). Rows are measured by gui as built
(`is_measured`, `row_height`, extent tree), so a custom item body (icon, description) is right without
the caller declaring a height. The default shadcn row is uniform, so the estimate is exact and nothing
shifts. Headings and separators are measured when built.
Item-aligned mode needs the anchor's offset: the anchor row is pinned (item 3), so it is built and measured
at open, and the existing "placed again" count (`select.rs: placed`, `positioning` `:1191`) places the list a
second time with `ListState::offset_of(anchor)` replacing the `option_heights` registry. No fixed-height rule,
no new gui API.

### 2. Keyboard: on data, highlight is not focus

Replace Select's "focus is on the option" model by the Listbox virtual model: the content node holds focus,
the highlight is `ListCore` (value + index, Selector, D226), `aria-activedescendant` names the
highlighted row. Reuse `Listbox::virtual_content`'s shape (`listbox.rs:1620-1645`): key handler runs
`me.with_options(|o| me.key(ev, o))` over an `Options` source, then `reveal()` calls
`ListState::scroll_into_view(index)` (`:1243-1250`). Arrows, Home, End, PageUp/PageDown, typeahead and the
closed-trigger typeahead (`select.rs:690`) walk `Items` by index (`collection.rs:28-60`,
`step_in_list` `:317`), so unmounted options are reached and an unmounted row is revealed. Disabled options are
skipped by `Items::focusable`. Wrap setting, Tab consumed, Escape and Enter/Space unchanged.
Pointer: hover highlights by row index; dragging onto an option (`select.rs:704`) hit-tests the built rows,
which are the only ones visible, so the hit maps back to an index through `ListRow::index`.

### 3. Focus and accessibility

- Focus is never on an unmounted node. The highlighted row is pinned built via
  `ListState::active_from` (`virtual_list.rs:1840`), so `aria-activedescendant` always resolves
  (`Listbox::set_virtual`, `listbox.rs:1587`).
- Set size and position: `ListRows::item_count`/`item_position` already give the option count and
  1-based rank skipping headings; the windowed each feeds AccessKit `set_position_in_set` / `set_size_of_set`
  (`gui/src/access.rs:1439-1441`). Rows must not carry their own `aria_pos_in_set` from a mounted index.
- Peers: reka's virtualizer sets `aria-setsize = options.length` and `posinset` per virtual item
  (`references/reka-ui/packages/core/src/Listbox/ListboxVirtualizer.vue:166`; docs say the integrator must,
  `references/reka-ui/docs/content/docs/components/scroll-area.md:313`) and matches typeahead by string, which
  loses repeated labels (`ListboxVirtualizer.vue:250-264`). We match by index. reka's own Select is
  not virtualised, which is the gap this closes.
- Moving from real item focus to activedescendant changes what a focus-order test sees: the option has no
  focus ring from `:focus`; the look reads `is_highlighted` (already how Combobox and Command render).

### 4. Small lists: no threshold

One path. The window costs a viewport of rows plus the prefetch margin, which for n <= visible is all of
them; there is no second code path to keep equal to a cold rebuild. A threshold would need its own
cold-check variant and a switch that remounts rows. Revisit only if `slice_measure` shows n=10 open
`instr` or `alloc` more than 20 percent above the current mounted numbers.

### 5. Data model and the API

- Select owns `Rc<dyn Options<T>>`-style data (`Options`, `listbox.rs`; `options_fn` `:376` for a million
  options) and a flat `Row { Item(i), Label(g), Separator }` list for presentation, as Command does
  (`primitives/src/command.rs` `Row`). `Known` list is derived from the data: delete `keep_known`,
  `Parts.boxes`, `Parts.option_heights`, `alignment_parts` registry (anchor text is found by the anchor row
  when built).
- shadcn `SelectItem` becomes a description of data (value, label, disabled) plus a body builder
  `Rc<dyn Fn() -> Vec<Element>>` that runs once per mounted row, not at description time.
  `SelectSlots::push/each/show/dynamic` collect descriptions only (plain data, no nodes, no bindings), so
  hand-written content still works and a data-driven caller passes an indexed source. No mounted path remains.
- Group heading and separator rows are flat rows; `group()` / `group_label` keep `role=group` naming on the
  heading row and the `aria-labelledby` relation points to the heading when built.

### 6. Command filtering

No change to the contract. Filtering rebuilds the flat `Row` list; the window's source reads it
(`command.rs:490-493`), the highlight is kept by value and found again by index
(`listbox.rs:39-45`), and `active_from` pins it. Add a Command measure at n=1000 and n=10000 filtering
to the harness so the claim is checked (Command has no measure at n today). Select has no filter.

### 7. Lane

**Port lane, no gui change.** gui already provides `virtual_each_in`, `ListState::{active_from,
scroll_into_view, offset_of, fit_rows}`, `ListRows` with item position, and AccessKit set position. The
change is in `primitives::select` (behaviour) and `shadcn::select` (look). If item-aligned placement needs
a gui hook that `on_layout`/`offset_of` cannot give, the engineer stops and files `guard.py issue` (D112);
it does not patch gui.

## Acceptance

`slice_measure` (`crates/shadcn/tests/slice_measure.rs:156-240`), add n=10000 to `select_open_close`:

- `select open/close` and `options mount` bindings equal at n=1000 and n=10000, and bounded by visible rows
  plus margin (about 60 at 600 px; the cap is the n=1000 value after the port). Today 4n+5.
- `setups` and `unmounts` do not rise vs `tools/measures.txt` rows at 759a81e4.
- `alloc`/`frame_alloc` at open/close equal across n (today ~30/14 per option).
- All scenario tests also with `GUI_COLD_CHECK=1`; filtered to select tests only (D238).

Tests to write (red first):

1. Failure classes (`docs/failure-classes.md`): highlight on an unmounted row (Home, End, PageDown to a row
   never built, type a letter whose match is off-window) reaches it, reveals it and activedescendant names it;
   the option list replaced or spliced while highlighted (highlight follows by value, let go if gone);
   close while a scroll button steps (`stepping` timer) and while the highlighted row is scrolled out;
   a late `on_pick` answer after the options changed; disposal of the select mid-key; repeated labels stay
   apart in typeahead.
2. List-window generator: extend the seeded generator with Select-shaped edits (splice at, insert above the
   highlight, disable the highlighted option, replace the whole source, toggle open, resize viewport),
   referee = cold rebuild of the same data; also assert set size/position of the built rows equal the cold
   rebuild's.
3. A11y: `aria-setsize` equals the option count and `posinset` skips headings, at n=10000.
4. Item-aligned: anchor row sits on the value part with and without groups above it (the existing
   `shadcn/src/select.rs:1020-1030` assertion, with a 10000-option list and the anchor at row 9000).
5. Measure harness: the mount, open, close counts above, with n=10 as well.

## Alternatives rejected

- Mounted rows plus lazy `each` chunks: still O(n) nodes for the known list and focus; no bound.
- Keep real focus on options and `keep_around_focus`: cannot reach Home/End or typeahead targets that were
  never built; peers patch this by strings (reka) and fail on repeated labels.
- Threshold (plain `each` below n): two paths, two cold checks, a remount at the switch.

## Revisit when

A custom row body cannot be measured before first placement and item-aligned lists visibly jump; the n=10
cost rises by more than 20 percent; a product need for non-uniform row virtualisation beyond gui's extent
tree; Select gains a filter (then it is Combobox).
