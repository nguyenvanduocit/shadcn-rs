# Research 2026-11-27: the M11 vertical slice (tabs, select, one virtual-list page)

Task SLICE (plan M11/M12, ADR-0026 "Migration", "The slice first"). This note covers the contracts the slice builds
that ADR-0026 has no peer section for: the behaviour of tabs and select written on the run-once model. ADR-0026
already records the peers for the engine parts the slice uses (keyed diff, leaving, identity, the windowed list), so
those parts get a short entry that says which rule the slice relies on.

Peers read: Reka UI (`references/reka-ui`, the Vue port of Radix, which shadcn-vue is built on; shadcn-ui only wraps
Radix, `references/shadcn-ui/apps/v4/registry/new-york-v4/ui/select.tsx`), Vue Vapor (`references/vue-minor`, the
3.6 `minor` branch: `runtime-vapor`; `references/vuejs` is 3.5 vdom), Leptos (`references/leptos`), and
dioxus-components (`references/dioxus-components`, Radix's API in Rust). Floem's `tab` and `dropdown` were checked
for contrast only. Solid is not in `references/` and was not read.

Shorthand used in this note: `RK` = `references/reka-ui/packages/core/src`, `VR` =
`references/vue-minor/packages/runtime-vapor`, `VC` = `references/vuejs/packages`, `DX` =
`references/dioxus-components/primitives/src`, `LP` = `references/leptos`.

## 1. The model value: controlled, uncontrolled, callback

**Peers.**
- Reka holds `modelValue` with `useVModel(..., { passive: modelValue === undefined })`, seeded from `defaultValue`
  (`RK/Tabs/TabsRoot.vue:68-72`, `RK/Select/SelectRoot.vue:112-122` for `modelValue` and `open`). Nothing selects a
  value by itself.
- Vue's `useModel` keeps a local copy synced from the prop. It writes locally only when the parent did not bind
  both the prop and `onUpdate:`, and it always emits (`VC/runtime-core/src/helpers/useModel.ts:40-104`). Two fixes
  force a re-sync: #10279 (the setter changes the value, the emitted value does not change) and #13524 (an emit
  restored within one tick) (`:85-104`; tests `VC/runtime-core/__tests__/helpers/useModel.spec.ts:386`, `:531`).
- dioxus-components `use_controlled` reads `memo(prop.unwrap_or(internal))`, but its setter always writes
  `internal` (`DX/lib.rs:118-133`). **Failure:** a controlled parent that refuses a change leaves the refused value
  in `internal`. If the prop later becomes `None`, the component jumps to that value.
- Floem's `Dropdown` shows the accepted item before `on_accept` runs (`references/floem/src/views/dropdown.rs:584-593`,
  `:262-277`). **Failure:** a parent that ignores the change still sees it on screen.

**Rule adopted.** ADR-0026 "The model value": three forms, the form fixed when the component is called, and one
equality rule. The slice adds two checks, both of which the peers above fail:
1. A controlled write the caller refuses leaves the visible value equal to the model. No internal copy takes it.
2. The form cannot change after the call, so the dioxus jump (an internal value revealed when the prop goes away)
   cannot happen.
Today's `tabs_controlled_by_a_value_only_asks` (`crates/primitives/tests/structure.rs:2769`) and
`a_caller_refuses_a_select_choice` (`crates/primitives/tests/select_lists.rs:2816`) hold rule 1 on the legacy path.
The slice keeps both tests and runs them on the run-once path.

**Gap.** None against the ADR. `UseModel<P, T>`'s `P` and the props signal (`crates/gui/src/component.rs:517`,
`:553`) must go before the slice can call `use_model(bind)`. That is gui API the slice needs first (see the plan's
open questions).

## 2. Roving focus and the tab stop

**Peers.**
- Reka tracks the tab stop by item id (`currentTabStopId`, `RK/RovingFocus/RovingFocusGroup.vue:75-78`,
  `RK/RovingFocus/RovingFocusItem.vue:35-37`, `:132-141`). It reads order from the DOM at each key press
  (`RK/Collection/Collection.ts:39-54`; test "getItems() returns items in DOM order even when registration order
  differs", `RK/Collection/Collection.test.ts:93`). Arrow keys start from `event.currentTarget`
  (`RovingFocusItem.vue:83-100`). Entering the group goes to the active item, then the highlighted one, then the
  current stop, then the first (`RovingFocusGroup.vue:102-112`).
- **Failures in reka, untested:**
  - Removing the tab-stop item leaves `currentTabStopId` pointing at a dead id, so every item has tabindex -1. Only
    the group's own tabindex 0 gets the keyboard back in (`RovingFocusGroup.vue:85-116`, `:152`).
  - Removing the focused node drops focus to `<body>`.
  - Removing the selected tab leaves `modelValue` naming nothing, so no panel shows.
- dioxus-components keys focus by a caller-supplied index (`DX/tabs.rs:288`, `:317`). It re-keys focus on reindex
  (`DX/collection.rs:389-408`) and clears focus when the focused item unregisters (`:103-115`, `:376-386`). Its own
  `references/dioxus-components/complaints.md:40` asks for the ordering index to be passed in.
- On a keyed move, Vapor (`VR/src/block.ts:330-380`, `insertBefore`) and Leptos (`LP/tachys/src/view/keyed.rs:672-781`)
  move DOM nodes, and a browser drops focus from a moved node. No peer has code or a test that keeps focus through a
  keyed move.

**Rule adopted.**
- Order comes from the tree, as reka reads it from the DOM. Here `Members` publishes after layout in tree order
  (`crates/gui/src/members.rs:1-9`; ADR-0026 "Lists": "Test: after a keyed move, the list equals the source order").
- The tab stop is a `FocusId` made in the trigger's own mount (`crates/primitives/src/roving.rs:233-240`), so it
  belongs to the key and moves with the row.
- A removed stop falls back by the rule the module already states (`crates/primitives/src/tabs.rs:19`: the selected
  tab, else the one focused last, else the first usable). That fixes reka's dangling id.
- A removed focused trigger gives focus back by K4d's "focus returns as the exit begins". It never drops to the
  window root.

**Gap against our goals.** Keeping focus through a keyed move is not solved by any peer. We own the tree, and a kept
key is the same node (ADR-0026 "A kept key is the same row: … same focus"). The slice's reorder scenario is the
first end-to-end proof of that through primitives and shadcn.

## 3. Typeahead, including items that arrive late and items outside the window

**Peers.**
- Reka `useTypeahead`:
  - The buffer is `refAutoReset('', 1000)`.
  - A repeated single character collapses to one.
  - The search starts from the current match, which is excluded for a one-character search.
  - Matching is case-insensitive `startsWith`.
  (`RK/shared/useTypeahead.ts:16`, `:78-96`.)
- On a closed trigger, reka chooses without opening (`RK/Select/SelectTrigger.vue:87-93`). Space joins a search
  once one has started (`RK/Select/SelectContentImpl.vue:208-214`). Tests are under "given typing on a Select
  trigger", `RK/Select/Select.test.ts:466-603`, including that items with the same text cycle (`:545`).
- **Late items:** reka re-reads the collection at every key press (`useTypeahead.ts:32`), so items mounted after
  the list opened are found. No peer has a test for items that arrive asynchronously.
- **Outside the window**, reka's virtual listbox matches over the full options array, then calls
  `scrollToIndex`, waits a frame, and highlights (`RK/Listbox/ListboxVirtualizer.vue:250-264`, `:325-341`). Two
  failures, both found by reading the code and untested:
  - It maps the match back by text equality (`:332`), so of several options with the same text it always lands on
    the first and cannot cycle.
  - `Number(activeElement.dataset.index)` is `NaN` when focus is on no row, and the next line throws (`:327-328`).
- dioxus matches by fuzzy distance, not by prefix (`DX/select/text_search.rs:8-31`). We do not adopt it: verdict
  compares against reka behaviour.

**Rule adopted.**
- Reka's matching rule, already in `crates/primitives/src/typeahead.rs:107-154` (`next_match`). The slice keeps it.
- Over a windowed list, the search runs over the data source (`listbox::Options`, `crates/primitives/src/listbox.rs:368`)
  by index, never by mapping text back. The current match is the highlighted key's index in the source now. The
  match is pinned into the window, as K4c pins the active row, and highlighted by key in the same turn, with no
  frame of delay.
- An item that arrives after a key press is matched at the next key press, as in reka. The buffer is not reset by
  a change of items.

**Gap.** No peer tests typeahead over a virtual source with duplicate labels, or with focus on no row. The slice
writes both tests.

## 4. A select's options are known while it is closed

**Peers.**
- Reka teleports the closed content's items into a detached `DocumentFragment` that counts as a collection slot
  (`RK/Select/SelectContent.vue:37-44`, `:62-72`). So `SelectValue` and the trigger's typeahead work closed, and
  the items are the same instances when the list opens. `SelectValue` builds its label from `optionsSet`, filled by
  each `SelectItemText` on mount (`RK/Select/SelectItemText.vue:29-51`, `RK/Select/SelectValue.vue:31-46`).
- Reka tests:
  - "shows the selected option once the menu closes, before any timer runs" (`RK/Select/Select.test.ts:623`)
  - "shows the placeholder when the selected option is removed" (`:701`)
  - "should still select after the content has been opened and closed" (`:520`)
- **Failures in reka:**
  - An item whose text changes after mount leaves the trigger's label stale, because the text is read once on
    mount (`SelectItemText.vue:29-46`).
  - A selected item removed while the list is open leaves `selectedItem` pointing at the removed element
    (`SelectContentImpl.vue:254-280`).
- dioxus renders a closed listbox's children with no wrapper, so they stay registered
  (`DX/select/components/list.rs:172-174`).

**Rule adopted.** Ours is already reka's rule, done without a fragment: closed, the content stays laid out, dormant
and out of flow (`crates/primitives/src/select.rs:15-22`, `:696-707`). The options are the same instances open and
closed, and the test `crates/shadcn/src/select.rs:692-742` checks it (`PROBES == (3, 0)`).

On the run-once path two things change:
1. **The label is a binding.** It reads the option's label signal, so the trigger follows a label edit. This fixes
   reka's stale label.
2. **Opening and closing cannot rebuild the wrapper.** Today `list()` wraps the root in `popper(…)` and
   `gui::deferred(placement, …)` only when open (`crates/shadcn/src/select.rs:438-477`). The old path re-renders and
   patches that. Under run-once, a wrapper chosen by `open` is a structure change, and a `show` or `dynamic_view`
   over it would remount every option. The run-once form needs a layer whose placement, or whether it is a layer
   at all, is bound to a closure on one retained node. That is a gui contract the slice cannot invent alone (plan,
   question A1).

**Gap.** No peer keeps one set of option instances across open and closed without a DOM trick. Reka needs a
teleport into a fragment, and dioxus renders without wrappers, so it has no floating layer while closed. A bound
layer on one retained node is new here.

## 5. Item-aligned positioning

**Peers.**
- Reka's `SelectItemAlignedPosition` needs five elements: the trigger, `SelectValue`, the viewport, the selected
  item and its text (`RK/Select/SelectItemAlignedPosition.vue:49-58`).
- Horizontally it lines up the texts and clamps to a 10 px margin (`:68-95`). Vertically it pins to the top or
  bottom and scrolls the viewport (`:132-182`).
- It places once after mount, again when the trigger resizes, and once more when a scroll button mounts
  (`:200-222`).
- **Failures in reka:**
  - Without a `SelectValue`, `position()` never runs, so the list is never placed and focus never moves (`:50-58`).
  - The selected item is recorded once, in `onMounted` (`SelectContentImpl.vue:254-280`).
- Popper mode is `PopperContent` with `align: start` and `collisionPadding: 10`
  (`RK/Select/SelectPopperPosition.vue:12-37`).

**Rule adopted.** Keep reka's geometry. It is already ported as `Positioning::Over { part, anchor_part, … }` and
the item-aligned re-placement when the up button comes (`crates/primitives/src/select.rs:761-790`). On run-once,
the anchor cannot be named by moving a key. Today the anchor option's text gets `key(aligned_key())`, chosen in
render (`crates/shadcn/src/select.rs:639`, `:657`), and a key is identity, fixed at mount (ADR-0026 "Lists"). The
anchor must be named by a handle (`NodeRef`) that a binding points at the anchor option, and resolved at layout.
The trigger's value part (`value_key()`, `:61`) becomes a `NodeRef` too. This changes `Positioning::Over`'s fields
(plan, question A2).

**Gap.** Reka's stale `selectedItem` cannot happen once the anchor is a binding read at placement. A missing value
part is reported (as a missing root is, `crates/primitives/src/context.rs:51-88`) instead of leaving the list
unplaced.

## 6. Presence, and closing then reopening while the exit plays

**Peers.**
- Reka's `usePresence` is a state machine: `mounted --ANIMATION_OUT--> unmountSuspended --MOUNT--> mounted`
  (`RK/Presence/usePresence.ts:28-40`).
  - A reopen during the exit is the same element: `MOUNT` from `unmountSuspended`.
  - The abandoned exit's late `animationend` is filtered by animation name, or ignored in `mounted` (`:107-123`).
  - An exit whose animation has the same name as the entry's unmounts at once (`:92-100`).
  - Tests: "reopens while the exit animation is still running" (`RK/Select/SelectExitAnimation.browser.test.ts:145`),
    and races at `RK/Presence/Presence.test.ts:337`, `:358`.
- Vue Vapor default mode does **not** revive. The new branch's `beforeEnter` finishes the old leave early (`earlyRemove`,
  `VR/src/components/Transition.ts:347-360`). In `out-in` mode, toggling back to the in-flight key is "a no-op
  rather than a revival of the outgoing branch" (`VR/src/fragment.ts:400-404`; tests
  `VR/__tests__/components/Transition.spec.ts:2632-2671`, `:4369-4387`). Only `v-show` cancels the leave on the same
  element (`VR/src/directives/vShow.ts:163-167`).
- Vue bug reports in the same area: #8105, #14727, #16359, #12091 (`VC/vue/__tests__/e2e/Transition.spec.ts:2705`,
  `:1482`, `:4360`, `:3995`; `VC/runtime-core/__tests__/components/BaseTransition.spec.ts:1614`, `:1658`).
- Leptos `AnimatedShow` revives the same children: `show` never went false, and the timer is cleared
  (`LP/leptos/src/animated_show.rs:72-92`). **Failure:** the exit ends on a fixed `hide_delay`, not on the
  animation, and a second hide does not clear an older timer.
- dioxus `use_animated_open` hides only "if still closed" after `getAnimations().finished` (`DX/lib.rs:244-283`,
  `:274-278`).

**Rule adopted.** ADR-0026 "Leaving" (K4d): the same instance is revived, entering from the progress its exit had
reached, with one layer entry. Reka and Leptos agree with this, and Vapor does not. The slice does not choose a
presence rule. It has to decide **which slice overlay** the scenario runs on:
- The select today plays no exit by design: its content is kept mounted and hidden at once
  (`crates/primitives/src/select.rs:83-85`).
- shadcn-vue's `SelectContent` animates out (`data-[state=closed]:animate-out`), and reka's select test above
  reopens during that exit.
- So either the select gains an exit on its kept-mounted content, or the scenario runs on a tabs panel. A tabs
  panel unmounts and plays its exit (`crates/primitives/src/tabs.rs:33-36`) but is not an overlay.
This is plan question A3.

**Gap.** Reka revives by animation-name bookkeeping on one DOM element. We revive a whole frozen subtree (scope,
layers, focus scopes) from a control node's leaving list. No peer revives layers and focus scopes.

## 7. Keyed lists of triggers, options and rows

**Peers.**
- Vapor `createFor` keeps one `shallowRef` each for item, key and index per row. It writes them on reuse
  (`VR/src/apiCreateFor.ts:603-618`), moves only rows outside the LIS (`:771-858`), and moves rows back to front
  without transition hooks (`:360-417`). The test "no cascading DOM moves" counts `insertBefore` calls
  (`VR/__tests__/for.spec.ts:2530-2647`).
- Leptos never gives a kept row new data. `view_fn` runs on add only, and a move calls only `set_index`
  (`LP/tachys/src/view/keyed.rs:723-747`). Its diff is not an LIS (`:512-592`).

**Rule adopted.** K4a as built (`crates/gui/src/component/control.rs:1-30`), which follows Vapor. Three slice uses:
- Tab triggers and panels are rows keyed by tab value.
- Select options are rows keyed by option value.
- The virtual page's rows are `virtual_each` rows keyed by data key (`crates/gui/src/list/virtual_list/windowed.rs:251-300`).
A row's label and disabled state come from `Row::item()` read in bindings.

**Gap.** None. The slice is the first caller outside gui tests.

## 8. A trigger's link to its panel

**Peers.** Reka gives each part an id from the value. A trigger's `aria-controls` is set only while a content of
that value is registered (`RK/Tabs/TabsTrigger.vue:29-32`, `RK/Tabs/TabsContent.vue:35-49`). Tests check: absent,
present only with matching content, updated when the content's value changes, kept in sync with the id
(`RK/Tabs/Tabs.test.ts:186`, `:205`, `:244`, `:269`). Reka's failure: the value goes into the id unescaped
(`RK/Tabs/utils.ts:6-12`).

**Rule adopted.** Already ours. A relation reaches a node only while it is in the tree
(`crates/primitives/src/tabs.rs:27-31`), and nodes are issued per value and held while a tab or panel of that value
is mounted (`gui::Keyed`, `tabs.rs:303-312`). On run-once, `Keyed::hold` is released exactly when the mount's scope
ends (ADR-0026 "What becomes of the old mechanisms"). Reka's "updated when the value changes" case cannot happen:
a trigger's value is fixed per mount (a key).

## 9. The highlight in a windowed list, and select inside a virtual list

**Peers.**
- Reka's `ListboxVirtualizer` keys rows by index. It keeps the highlighted row and its neighbours in range with a
  custom `rangeExtractor` (`RK/Listbox/ListboxVirtualizer.vue:79-96`), and follows the highlighted option by value
  across option changes (`:100-148`).
- Its regression tests cover these cases (`RK/Combobox/ComboboxVirtualizer.browser.test.ts`):
  - the list gets shorter (`:40`)
  - the highlighted option is scrolled away (`:52`)
  - an option is removed before it (`:120`), inserted before it (`:136`), or removed in its place (`:148`)
  - the list is sorted the other way (`:160`, `:174`)
  - the highlight follows objects by key (`:184`)
  - the highlight is released when its option goes (`:197`)
  - focus leaves in the same tick (`:209`)
  - the row is kept mounted out of view (`:244`, `:255`)
- The same set is in `RK/Listbox/ListboxVirtualizer.browser.test.ts:59-149`.
- Focus on removal: "moves focus to the new item when the focused item is removed in the same update" and "moves
  focus to the first option when a virtual list is cleared with focus inside"
  (`RK/Listbox/Listbox.browser.test.ts:138`, `:196`; `RK/Listbox/ListboxRoot.vue:302-321`).
- No peer has a select inside a virtual list, or a test for one. Dioxus has `virtual_list.rs` but does not connect
  it to select.

**Rule adopted.**
- Reka's behaviour, with keys in place of indexes: the highlight belongs to the option's key.
- The highlighted key's row is pinned (ADR-0026 "The windowed list": active row pinned) and follows its key across
  inserts, removes and sorts.
- A removed highlighted option releases the highlight, and focus goes to the list, as `Select::item` already does
  on hover-out (`crates/primitives/src/select.rs:914-920`).
- Rows are never pooled across keys (ADR-0026), so reka's index-keyed row reuse, and the stale state it risks,
  does not arise.

**Gap.** "Select inside a virtual list" has no prior art. In the slice it means two cases:
1. A select in a row of the virtual page. The row leaves the window and returns while the select is open or its
   exit plays.
2. The listbox's own virtual mode (`Listbox::set_virtual`, `crates/primitives/src/listbox.rs:1168-1260`, used only
   by tests today) moving from `virtual_list` to `virtual_each` (issue K4c, `docs/issues.tsv:30`).
For case 1, the rule is that the open list's layer and focus scope belong to the row's scope. A row that leaves the
window while its select is open is pinned: it holds focus, and a row holding focus is pinned by K4c.

## What the slice adopts, in one table

| Sub-problem | Rule | From | Failure it avoids |
| --- | --- | --- | --- |
| Model value | 3 forms fixed at call; refused write leaves the model shown | ADR-0026; reka `useVModel` | dioxus `internal` keeps a refused value; Floem shows unaccepted value |
| Item order | Tree order, published after layout | reka `getItems`; `Members` | Mount order showing after a keyed move |
| Tab stop | `FocusId` of the trigger's mount; removed stop falls back | reka by id; ours | reka's dangling `currentTabStopId` |
| Focus on move | Kept: same node | ours (gap) | Vapor/Leptos `insertBefore` drops focus |
| Typeahead | reka `getNextMatch`; virtual: by index over data | reka | reka virtual text-remap and `NaN` index |
| Closed options | Same instances, dormant; label bound | reka fragment; ours | reka stale label |
| Open/close | One retained node, layer bound (A1) | gap | Remount of every option on open |
| Item-aligned anchor | `NodeRef` bound, not a moved key (A2) | reka geometry | Stale `selectedItem`; key as identity |
| Reopen during exit | Same instance revived (K4d) | reka, Leptos, dioxus | Vapor's new mount |
| Keyed rows | K4a LIS + row signals | Vapor `createFor` | Leptos rows that never get new data |
| Panel link | Relation only while in tree; nodes per value | reka `contentIds` | Dangling `aria-controls` |
| Virtual highlight | By key, row pinned, released on removal | reka virtualizer | Index-keyed row reuse |
