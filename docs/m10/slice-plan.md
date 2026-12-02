# SLICE plan: tabs, select and one virtual-list page on the run-once model

Task SLICE (wave 2, critical). Sources: plan M11 ("Scenario nhận của lát cắt"), ADR-0026 ("Migration", "The slice
first", "Acceptance scenarios"), AGENTS.md ("For M11/M12, use tabs, select, and a virtual-list page…"). Peer research:
[research-2026-11-27-slice.md](../research-2026-11-27-slice.md). This is the pre-code phase. No production code is
written until K4d and K4e close and questions A1–A6 below are answered.

**Done means.** Tabs, select and the chosen virtual-list page have moved completely through gui, primitives,
shadcn, their demos and their tests. They contain no `Part`, no legacy `component(props, setup)`, no `on_updated`,
no render counter and no `is_cold_render`. The three acceptance scenarios pass with `GUI_COLD_CHECK=1`. Verdict,
bench and stress do not regress against B0. K6 (typed parts) follows on the slice.

## 1. What the slice replaces (legacy-path map)

Abbreviations: `P/` = `crates/primitives/src/`, `S/` = `crates/shadcn/src/`, `G/` = `crates/gui/src/`, `D/` =
`crates/shadcn/examples/docs/`, `PT/` = `crates/primitives/tests/`.

### gui (API the slice calls; the old forms stay beside it until K8)

| Where | Legacy use | Run-once heir |
| --- | --- | --- |
| `G/component.rs:835` | `component(props, setup)`: a render closure that runs again | A body that runs once. Before K8 it is written as an old `component` whose setup builds the description and whose render returns it (ADR-0026 "Migration", "the other direction needs nothing new") |
| `G/component.rs:517`, `:553` | `UseModel<P, T>`, `use_model(props, pick)` | `use_model(bind) -> UseModel<T>` (ADR-0026 "The model value"). **Missing in gui today** |
| `G/element.rs:1232` | `Div::member(list, value)`: the value is fixed when the element is built | The member's value must follow bindings (`Item::active`, `availability`, `label`). **Missing**; question A4 |
| `G/component.rs` (no such function) | `legacy(element)` boundary (ADR-0026 "Migration") | **Missing.** The docs demo wrapper needs it, or ruling A6 |

### primitives

| Where | Legacy use (read at render, or structure chosen at render) | Heir |
| --- | --- | --- |
| `P/tabs.rs:128-130`, `:166-175` | `Tabs<P, T>` takes `UseModel<P, T>` | `Tabs<T>` over `UseModel<T>` (K8 list: drop the `P` parameter) |
| `P/tabs.rs:305-312` | `link` "held while the calling render's output may be on screen" | `Keyed::hold` released when the mount's scope ends |
| `P/tabs.rs:320` | `aria_orientation(self.options().orientation)` read at render | A closure |
| `P/tabs.rs:360-374` | `indicator_part` returns `Option<Div>` from `placed.get()` at render | `show(placed, bar)` |
| `P/tabs.rs:381-387` | `trigger` reads `is_selected` at render into `aria_selected(bool)` and `Item::active(bool)` | Closure for `aria_selected`; bound member value (A4) |
| `P/tabs.rs:419-432` | `presence()` / `panel()` choose `Element::Empty` or a hidden node at render | `show` with exit (not kept), or bound `invisible` and `inert` (kept) |
| `P/presence.rs:63-71`, `:136-148` | `Presence::render` / `Present::render` return structure from a value read at render | `Presence` becomes a control-node helper: `show` for `Gone`, bindings for `Kept` |
| `P/roving.rs:223-240`, `P/collection.rs:204` | `member` / `item` register a fixed `Item` | Bound item fields (A4) |
| `P/select.rs:559-575` | `trigger(d, open: bool)` reads `availability`, `required`, `shown()` at render | Closures for `aria_expanded`, `aria_required`, `aria_value`, disabled; handlers always attached, gated on availability inside |
| `P/select.rs:696-722` | `content(d, open: bool)` returns either a dormant node or a layer node | One node, layer and dormancy bound (A1) |
| `P/select.rs:761-790` | `viewport` reads `placed.get()` at render so the item-aligned re-placement renders again | Re-placement as a layout request on the bound layer, no render (A1/A2) |
| `P/select.rs:873-897` | `item` reads `availability.get()` and `value.get().holds()` at render into a fixed `Item` and `aria_selected(bool)` | Closures; bound member value |
| `P/select.rs:514-525` | `refresh()` rebuilds `known` from all items. shadcn calls it from every option's setup (`S/select.rs:608`) | One rebuild per layout pass of the collection (`on_laid_out`), not one per mount (class 13 below) |
| `P/listbox.rs:1168-1260` | Virtual mode on `virtual_list` (render-time window) | `virtual_each` (issue K4c, `docs/issues.tsv:30`) |

### shadcn

| Where | Legacy use | Heir |
| --- | --- | --- |
| `S/part.rs` (whole file) | `Part<P>`, `PartProps`, `Slot` | Not used by tabs or select after the slice. K8 deletes it once S8 is done |
| `S/tabs.rs:52-72` | `tabs()`: `Part`, `component(p, …)`, `use_model(props, pick)`, render returns `slot.clone()` | A run-once function. API shape is question D1 |
| `S/tabs.rs:118-145` | `tabs_list` render re-decorates the slot | Decorated once |
| `S/tabs.rs:199-242` | `tabs_trigger` render reads props, `is_selected`, `theme()`, and `.when(active, …)` | Closures on `background`, `shadow`, `text_color`, `border_color` |
| `S/tabs.rs:248-263` | `tabs_content` render calls `tabs.panel` | Panel via primitives' `show` or kept form |
| `S/select.rs:214-244` | `select()` root: `Part`, `use_model(props, pick)` ×2, `watch(props…)` for `disabled` and `required` | `use_model(bind)`. `disabled` and `required` become `impl IntoValue<bool, M>` |
| `S/select.rs:232-241` | Render reads `is_open`, `is_empty`, `.when(empty, …)` | Closures |
| `S/select.rs:333-360` | `select_value` render reads `shown()`, `key(value_key())` | `text` bound to `shown()`. Anchor by `NodeRef` (A2) |
| `S/select.rs:378-422`, `:436-477` | `select_content` / `list()`: `popper(…)` and `gui::deferred` only when open; scroll buttons `up.then(…)` / `down.then(…)` | One retained node with a bound layer (A1). Buttons via `show` |
| `S/select.rs:503-545` | `select_group` / `select_label` as `Part` | Run-once functions |
| `S/select.rs:594-627` | `select_item` legacy `component`; setup calls `refresh()`, `watch(props)`, `on_unmounted(refresh)` | A run-once row. Registration by mount, no per-mount refresh |
| `S/select.rs:629-675` | `item()` reads `holds`, `anchor`, `is_highlighted` at render; `item_text.key(aligned_key())` moved by render; check icon `chosen.then(…)` | Closures; `NodeRef` anchor; check icon by bound `invisible` (keeps the box, matches CSS) |
| `S/select.rs:681-690` | `FormControl for Part<SelectProps<M>>` | `FormControl` on the run-once select |
| `S/select.rs:692-760` | Test uses a legacy `component((), …)` probe | Probe through `on_cleanup` in a run-once view |

### Demos and tests

| Where | Legacy use |
| --- | --- |
| `D/pages/tabs.rs:18-21` | `Render = Box<dyn Fn() -> Element>` rebuilds the page each render |
| `D/pages/select.rs:74-160` | Same; builds 4 selects per render |
| `D/docs/component.rs:237-245` | Every demo of every page sits inside `tabs` (Preview / Code). This is why `legacy(element)` exists (ADR-0026) |
| Virtual page (A5): `D/pages/command.rs`, `S/command.rs:403` | `virtual_list_in` render-path window |
| `PT/structure.rs:388-415`, `:498-556` | Tabs built through legacy `component` with `Bind` as `P`; indicator test counts renders |
| `PT/blocks.rs:86-116`, `:175-195` | Roving test counts renders and branches on `is_cold_render()` |
| `PT/select_lists.rs:295-430` | `select_ui` legacy component, render reads `is_open`, `can_scroll` |
| `PT/select_lists.rs:3028-3120`, `:3651-3760` | Virtual listbox tests on `virtual_list` |
| `PT/laid_out_alloc.rs:17-40` | Tabs allocation test on the legacy path |
| `S/tabs.rs:265-302` | Shadcn tabs test (a Scenario; kept, its builder changes) |

## 2. Order of work

Each step leaves the tree compiling, and the old path keeps working for every other family.

0. **Gate.** K4d and K4e are done (section 7). A1–A6 are answered by the architect, and D1–D3 by the
   performance-dx lead. Claim the paths the answers name.
1. **Failure-class tests and acceptance scenarios, written first and shown red** (sections 3 and 4). They live in
   new files, so nothing else is touched: `crates/primitives/tests/slice.rs` (tabs, select and listbox on primitives
   alone) and `crates/shadcn/tests/slice.rs` (the acceptance scenarios through shadcn). Record each red run in the
   round's done message.
2. **gui**, beside the old path, each with its own test:
   - `use_model(bind)`;
   - a bound member value (A4);
   - a bound layer on one retained node (A1);
   - `Positioning::Over` by `NodeRef` (A2);
   - `legacy(element)` (A6).
   No engine path that K4d or K4e owns is edited. A change needed there goes back to its owner.
3. **primitives**, bottom-up:
   - `presence`, then `roving` and `collection` (bound items);
   - `tabs`, then `listbox` (virtual mode on `virtual_each`), then `select`.
   Port the existing behaviour tests listed in section 1 (assertions unchanged; render counters become probe or
   mount counts) and the a11y snapshots (`crates/primitives/tests/snapshots`). The other families that use
   `Roving`, `Collection` or `Presence` keep compiling through the old forms until their S8 family.
4. **shadcn**: `tabs.rs`, `select.rs`, and the virtual page's component (A5), all run-once. The fixed-value builder
   methods take `impl IntoValue` (D1).
5. **Demos**:
   - `D/pages/tabs.rs`, `D/pages/select.rs`, the virtual page;
   - the docs demo wrapper `D/docs/component.rs:237-245` as run-once tabs, with every other page's demo inside
     `legacy(…)`.
   Shot scripts unchanged.
6. **Measure and compare** (sections 5 and 6), then hand the round to review.

## 3. Failure-class tests, written first

Each test is shown failing on the current tree before the code it covers is written. For most of them, "today"
means the run-once form cannot be written yet: the API it needs is legacy-only. That counts as red for the step it
gates. Where the old path fails a behaviour, the mechanism is named.

| # | Class | Test (in `crates/primitives/tests/slice.rs` unless noted) | What it asserts | How it fails today |
| --- | --- | --- | --- | --- |
| 1 | Panic part-way | `a_tab_change_whose_on_change_panics_leaves_the_tabs_consistent` | Controlled tabs whose `on_change` panics on "b": the model is written before the callback (ADR-0026 table), the root is poisoned as ADR-0013's rule says, and the next frame's triggers, panels and a11y match the cold build | Not expressible: `on_change` reaches `Tabs` only through `UseModel<P, T>` with a props signal (`P/tabs.rs:172`). The run-once `use_model(bind)` is missing |
| 1 | Panic part-way | `a_panicking_option_label_binding_keeps_the_others` | A select option whose label closure panics: the other options' labels, the trigger's `shown()` and typeahead still work | Labels are fixed values read at render (`S/select.rs:629-675`); there is no label binding to panic yet |
| 2 | Re-entry | `on_change_that_reorders_the_tabs_it_came_from` | A tab's `on_change` writes the `each` source of the triggers (moves the chosen tab first) in the same turn: one commit, focus kept, no reentrant borrow | Triggers cannot be `each` rows: `tabs_trigger` is a `Part` (`S/tabs.rs:199`) |
| 2 | Re-entry | `a_select_on_pick_that_closes_and_disposes_the_select` | `on_pick` sets `open = false` and hides the select's parent `show`: no panic, the layer and focus scope go once, focus goes back to a live node | The legacy root re-renders inside the callback's turn. Shown red by the run-once form not existing; the old path to be checked when the test is written |
| 3 | Disposal mid-flight | `a_select_removed_while_its_scroll_button_steps` | Pointer resting on the down button (`SCROLL_EVERY` timer, `P/select.rs:800-860`), then the select's row is removed: the timer never fires into the disposed select, and nothing is counted as delivered | Expected to pass on the old path (timer owned by setup scope); written to keep it through the move to row scopes |
| 3 | Disposal mid-flight | `typeahead_reset_after_its_select_left` | Type "b" on a closed trigger, unmount the select before 1000 ms: the reset timer does not run | Same: guards the move |
| 4 | Unordered iteration | `tab_keys_after_a_keyed_move_follow_the_new_order` | After `[a, b, c]` becomes `[c, a, b]`, the Roving `Collection` equals source order (ADR-0026 "Members publishes order after layout"), and ArrowRight from `a` goes to `b` | Not expressible (triggers are not rows) |
| 6 | Repeated and mixed setters | `select_disabled_set_as_value_then_closure_then_value` (shadcn) | `.disabled(true).disabled(move \|\| d.get()).disabled(false)`: the last wins, by K4b's replace rule; the primitive's own `availability.apply` composes, never overrides the caller | `disabled` is a `bool` prop (`S/select.rs:150-158`); a closure does not compile |
| 6 | Repeated and mixed setters | `a_look_aria_selected_beside_the_primitive_one` | The look sets `.aria_selected(false)` on a trigger before `tabs.trigger` binds it: the documented rule (the primitive's binding replaces) holds | `aria_selected(selected)` is a value set at render (`P/tabs.rs:383`) |
| 7 | Nesting and wrappers | `tabs_inside_a_kept_panel_of_tabs` | The docs wrapper shape: outer tabs (preview, code) with `keep_mounted`, inner tabs in a panel. The inner tabs keep their value and focus while the outer panel is hidden, and Tab / arrows act on the right group | Legacy: both are `Part`s. Expressible only after the move |
| 7 | Nesting and wrappers | `a_select_inside_a_show_inside_a_tab_panel` | Opening, choosing and closing a select whose parent is a `show` branch inside a panel: one layer, focus back to the trigger, cold check green | Select content's layer wrapper is chosen at render (`S/select.rs:454-477`) |
| 7 | Nesting and wrappers | `select_in_a_virtual_row_open_while_the_row_scrolls_out` | A select in a `virtual_each` row, open: the row stays pinned while it holds focus (K4c). Closed and scrolled out, the row is disposed once | Rows of `virtual_list` are chosen at render; select is legacy |
| 8 | Identity across change | `reordered_tabs_keep_focus_motion_and_a11y_ids` | Acceptance 2's core at the primitive level (section 4) | Not expressible |
| 8 | Identity across change | `a_removed_tab_value_reissued_gets_new_panel_nodes` | Remove tab "b", add a new "b": `Keyed` issues new `NodeRef`s and the old AccessKit id never names the new panel (class 8 "stale id names a replacement") | `Keyed::hold` is "while the calling render's output…" (`P/tabs.rs:303-306`), not scope-exact |
| 8 | Identity across change | `select_options_reordered_while_open_keep_the_highlight` | Highlight on "banana", options reversed: the highlight and focus stay on banana's node (reka `ComboboxVirtualizer.browser.test.ts:160`) | Options are legacy instances |
| 9 | Introduced later | `a_duplicate_tab_value_made_by_a_later_edit_is_reported` | Two triggers come to share a value by an edit after mount: reported once, both shown (ADR-0026 duplicate rule) | Not expressible |
| 9 | Introduced later | `the_selected_option_removed_later_shows_the_placeholder` | Value "b" chosen, option "b" then removed: trigger shows the placeholder, `is_empty` stays false (reka `Select.test.ts:701`). Option "b" back: label back | To be checked on the old path when written; run-once form gates it |
| 9 | Introduced later | `the_selected_tab_removed_later_moves_the_tab_stop` | Selected tab removed: Tab into the list lands on the fallback, never on nothing (reka's dangling `currentTabStopId`) | To be checked on the old path; may already pass |
| 10 | State that switches off its way back | `an_option_disabled_by_a_bound_closure_comes_back_while_closed` | Option `disabled(move \|\| off.get())`, toggled on and off while the list is closed (dormant): typeahead on the trigger reaches it again | Option availability is fixed in `Item` at render (`P/select.rs:874-889`) |
| 10 | State that switches off its way back | `a_kept_panel_hidden_by_its_binding_comes_back` | `keep_mounted` panel hidden by its bound `invisible`/`inert`, then selected again: visible, in a11y, Tab reaches it | Panel's kept form is a value at render (`P/presence.rs:68`) |
| 12 | Check touching live | `a_cold_frame_mounting_options_writes_no_live_select_state` | Cold check on while options are added: the cold mount of the new option's view does not call the live select's `refresh()`, nor write `known`, `placed`, `buttons` or `boxes` (count writes through a probe watcher) | shadcn calls `s.0.refresh()` in the option's setup (`S/select.rs:608`), and a cold frame runs the view of a row the live tree lacks (ADR-0026 "What a cold frame runs") |
| 13 | Growth and quadratic scans | `mounting_n_options_rebuilds_the_known_list_once` | 1 000 and 10 000 options: rebuilds of `known` per commit equal 1, and the work per option is flat between the two sizes | `refresh()` per option setup rebuilds the whole list each time (`S/select.rs:608`, `P/select.rs:514-525`): N rebuilds of N |
| 13 | Growth and quadratic scans | `tab_changes_grow_nothing` | 1 000 changes of a controlled tab: `kept_tabs()`, `Keyed` entries, duplicate reports and the presence ledger stay bounded | Existing `tabs_let_go_of_a_thousand_values_in_linear_work` (`PT/structure.rs:3685`) covers values; this covers changes on the run-once path |
| 15 | State gated per mechanism | `a_leaving_tab_panel_runs_no_user_code` | Panel "a" leaving (exit playing) after switching to "b": its `clock::after` timer, its `watch`, its mailbox and port answer, its `on_measured` and its bindings do not run (ADR-0036's one gate) | Depends on K4d's gate. On the old path the ghost is an element with no scope, so it is not comparable |
| 15 | State gated per mechanism | `a_closing_select_with_an_exit_runs_no_user_code` | If A3 gives select an exit: during it, the scroll-step timer, typeahead reset, hover handlers and option bindings do not run | Select has no exit today (`P/select.rs:83-85`) |
| 16 | Shared flag across owners | `two_tabs_on_one_page_keep_their_own_pending_state` | Outer and inner tabs (the docs wrapper): inner switching with an exit in flight does not release or freeze anything of the outer, and the reverse | Depends on K4d's per-control-node pending state |

**Classes skipped:**
- **5 (laws the bound does not promise).** Tab and option values in the slice are `String` (shadcn) or `T: Eq + Hash`
  (`P/tabs.rs:166`). `each` already rejects non-reflexive items at compile time (`G/component/control.rs`, the
  `compile_fail` doc test). There is no new bound.
- **11 (a referee that shares its path).** The slice adds no cold check or referee. It runs under K4a's structural
  referee and K4e's identity referee. Its own probes (view and cleanup counters) are plain test counters outside
  the engine.
- **14 (lint holes).** The slice adds no lint. The K8 gate "zero callers of the old path" is K8's check.

## 4. Acceptance scenarios as Scenario tests

File `crates/shadcn/tests/slice.rs`. Every test:
- uses `Scenario::measuring`, `s.check_cold(true)`, and `s.play_motion()` where exits play;
- fails on any `FrameReport` error it does not expect.

**Probes.** A probe is a run-once view that counts its own runs and its cleanups (`on_cleanup`), as
`crates/gui/tests/k4d_presence.rs:68-125` does. Mounts and unmounts are read from the probes until K4f lands its
structure counts. After K4f, the same tests also assert `FrameReport` mounts, unmounts and moves.

1. **`a_controlled_tab_change_with_kept_panels_mounts_nothing`**
   - Setup: `tabs().model(value).keep_mounted(true)` with triggers a, b, c and probed panels.
   - Act: `s.act("controlled change", || value.set("b"))`.
   - Assert:
     - every probe count is unchanged (0 mounts, 0 unmounts);
     - in a11y, a is not selected and b is selected;
     - panel a is invisible and inert, panel b is shown;
     - the a11y delta names only the two triggers and two panels (K4b's "only that node in the a11y log");
     - `bindings` is exactly what those four nodes hold. The bound is recorded once from the first green run and
       pinned.
2. **`a_controlled_tab_change_mounts_the_opened_panel_and_disposes_the_old`**
   - Setup: same, panels not kept, no exit on panels.
   - Assert: panel b's view ran once, panel a's cleanup ran once, and no other probe moved (triggers, list, root).
   - Variant **`…_refused`**: `on_change` does not write the model. Nothing mounts, a stays selected, and the
     visible value equals the model (research §1, rule 1).
3. **`reordering_tabs_by_key_remounts_nothing_and_keeps_focus`**
   - Setup: triggers are `each(order, |v| v.clone(), view)` inside `tabs_list`. Tab into the list, ArrowRight to b
     (focus visible, b selected). b's focus-ring transition is mid-flight.
   - Act: `order.set([c, a, b])`.
   - Assert:
     - 0 mounts and 0 unmounts;
     - `focus::focused()` is b's handle;
     - b's ring transition continues from its progress (motion sampled by `NodeId`, K4e);
     - every trigger's AccessKit id is unchanged;
     - the Roving collection order is [c, a, b];
     - ArrowRight from b wraps to c.
   - The same assertions on two more lists:
     - **`reordering_open_select_options…`**: options reversed while the list is open, highlight on banana.
     - **`sorting_the_virtual_page_keeps_the_focused_row`**: the page's rows sorted while a row has focus.
4. **`closing_then_reopening_the_overlay_mid_exit_revives_it`** (the overlay is A3's answer):
   - Variant (a), the select content gains an exit:
     - Open, highlight an option, scroll the viewport 40 px, Escape (exit starts).
     - At half the exit, Enter on the trigger.
     - Assert:
       - the option probes are unchanged (same instances, no cleanup);
       - the viewport scroll is kept;
       - one layer in the stack, one focus scope;
       - opacity at reopen is no less than at the moment of reopen (enters from progress);
       - the anchor option is focused again (reka's open behaviour, `SelectContentImpl.vue:139-146`).
   - Variant (b), the scenario on a tabs panel:
     - a → b with an exit on panels; at half of a's exit, back to a.
     - Assert: a's probe has no new view run and no cleanup, the text typed in a's input is kept, b's exit plays,
       and the panel count is right at every step.
5. **Virtual page scroll** (the M11 goal, measured on the chosen page; counts from K4c's counters and, after
   K4f, the frame report):
   - wheel across one row boundary at 10 000 and at 10 000 000 source rows, with the same window;
   - assert rows mounted and disposed equal rows entered and left;
   - assert 0 unchanged siblings visited outside a re-base;
   - assert the counts are equal at both sizes.

## 5. Verdict

Compare against `crates/shadcn/verdict/baseline/vega.tsv` (B0) and the mapped React Radix example or Vue fallback in Chrome, light and dark (D185):
- `tabs`: TabsDemo.vue (52.5)
- `select`: SelectDemo.vue (70.8), SelectMultipleDemo.vue (70.8), SelectScrollable.vue (72.8)
- The virtual page (A5). If it is `command`: CommandDemo.vue (87.7), plus `combobox` (5 demos, 64.3–70.6) and
  `tags-input`, which share `S/command.rs`.
- Every page, once. The docs wrapper puts each demo inside run-once tabs, and a full run is the cheap guard that the
  wrapper shifts no demo box. Verdict crops to the demo box (`D/verdict.rs:1-9`), so any change shows as a shift.

A select exit (A3a) changes no still frame. If it changes one, record it in `better.tsv` with its reason.

## 6. Bench and stress

- **Bench:** `crates/shadcn/bench.sh tabs select <virtual page> combobox tags-input`, plus CI's
  `button card dialog table`, before and after on the same machine, light, quiet (1-minute load below the CPU
  count).
  - B0 rows (`crates/shadcn/bench.baseline.json`): `tabs` 48 464 instructions, 3 allocations; `select` 167 125
    instructions, 51 allocations; `command` 57 625, 6; `combobox` 42 695, 1.
  - No page may be SLOWER. A tab change and a select open must allocate no more than B0's steady frame. The M11
    goal: no map clone, no `HashMap` made, no path hashed on a value change.
- **Allocation test:** port `PT/laid_out_alloc.rs` to the run-once tabs and add a select open/close and value
  change case.
- **Stress:**
  - `cargo run --release -p shadcn --example stress -- --run --cold --cycles=0 --monkey=0` (CI), and the same
    without `--cold`, all scenes. The slice changes gui.
  - Scenes `list` (10 M) and `list1m` before and after, though they move with S8 (issue K4c), to show the gui
    additions cost nothing there.
- `GUI_COLD_CHECK=1 cargo test --workspace --locked`, and the docs pages with their scripts (`docs --shots`)
  under `GUI_COLD_CHECK=1`.

## 7. What waits for K4d, K4e and others

| Needs | From | Why |
| --- | --- | --- |
| Leaving list under `show` and `each`, freeze, revive, one gate for user code | K4d (active, r3/3) | Acceptance 4; tabs panel exit; class 15 and 16 tests. Its staged part (frozen layout bindings, `docs/issues.tsv:46`, the `ignore`d `a_leaving_branch_is_frozen_and_reads_nothing`) must land: a leaving panel's bindings must not run |
| `NodeId`s kept through a keyed move; held layers keyed by declarer; hidden kept offstage | K4e (active, r4/4) | Acceptance 3 (a11y ids, motion by id); select's one-node bound layer (A1) builds on `Extra::layers`; kept panels |
| Mount, unmount and move counts in `FrameReport`; "why did this binding run" | K4f (planned) | Acceptance 1–3 assert on probes until then; switch to engine counts when K4f lands. Does not block the slice |
| `Lay::each` / `Lay::show` under a typed container | L2 (planned, wave 2) | ADR-0026 line 194: the slice must exercise the typed-container row API before S8. Question A5 |
| Typed parts (`SelectCx<T>`) | K6 (wave 3) | Done on the slice afterwards. The interim API (D1) should not make K6 rewrite callers twice |

**No code starts in gui paths K4d or K4e hold** (`guard.py status`: `G/component.rs`, `G/component/control.rs`,
`G/element.rs`, `G/layout`, `G/layer.rs`, `G/motion.rs`, `G/list/virtual_list.rs` …). Steps 2–5 of section 2 begin
after both release their claims.

## 8. Open questions

**For the architect:**
- **A1. Select open/close on one retained node.** Today the content switches between a dormant in-flow node and a
  `deferred` layer by render (`S/select.rs:454-477`, `P/select.rs:696-722`). Run-once needs either:
  - (a) a `Div::layer` / `deferred` whose activation and placement are bindings on one node (K4e's held layers are
    reconciled by element, so this is a new contract); or
  - (b) options moved out of the popup into a registry that is always mounted, with `show(open, popup)` for the
    layer. That gives two instances per option, against reka's same-instance rule.
  Recommend (a).
- **A2. Item-aligned anchor.** `Positioning::Over { part, anchor_part }` names nodes by `ElementKey`, and the anchor
  option's key is moved by render (`S/select.rs:639`, `:657`). Under run-once a key is fixed identity. Should
  `Over` take `NodeRef`s, resolved at layout, with the anchor one bound to a closure?
- **A3. Which overlay carries "close then reopen while exiting".** Select plays no exit today by design
  (`P/select.rs:83-85`, ADR-0025 group 5, item 3). shadcn-vue animates its content out. Either:
  - (a) give select an exit on its kept-mounted content (a kept node playing an exit then going dormant is not
    K4d's leaving list; K4e says hidden starts no exit); or
  - (b) run the scenario on a tabs panel (K4d's path, but not an overlay); or
  - both.
- **A4. Members with bound values.** `Div::member(list, value)` fixes the value at build (`G/element.rs:1232`).
  `Item::active`, `availability` and `label` change after mount. Options:
  - a closure `member(list, move || item)` read at layout when the list fills;
  - `Item` holding signals.
  The old form stays for other families until S8.
- **A5. The virtual-list page and typed rows.**
  - Which page? Recommend `command`: listbox-like, active row pinned, filter gives inserts, removes and moves, B0
    verdict 87.7. It pulls `combobox` and `tags-input` (shared `S/command.rs`) into the verdict and bench set, or
    they keep a legacy `command`. A product-manager call on scope if that is too wide.
  - Does the slice run its rows under `Lay` (needs L2 first), or under a `Div` now with a second pass after L2
    and before S8?
- **A6. `legacy(element)`.** It does not exist yet. Does the slice build it, as the boundary the docs wrapper
  needs, or does the docs wrapper stay old with run-once tabs inside an old component ("the other direction needs
  nothing new")? The latter means the wrapper's demos are not "legacy demos inside run-once tabs" as ADR-0026
  states.

**For the performance-dx lead:**
- **D1. The interim shadcn API, before K6.** Keep the builder (`tabs().model(m).keep_mounted(true).child(…)`) as a
  run-once description whose reactive options take `impl IntoValue`? Or go straight to the closure-slot form K6
  will type (`tabs(model, |cx| …)`)? The builder keeps demos unchanged now and is rewritten at K6. The closure form
  is written once.
- **D2. Budgets for the slice's new costs.** What allocation and instruction budget applies to:
  - a tab change (keep-mounted and not);
  - a select open and close (bound layer);
  - a `known` rebuild per layout pass?
  Propose: no more than B0's steady frame on the `tabs` and `select` bench rows, and a select open allocating
  O(1) in option count.
- **D3. The binding-count pin in acceptance 1.** Pin an exact count of bindings run for a tab change, or a bound
  derived from the nodes touched? An exact pin is brittle to look changes. A bound per touched node keeps "only
  those nodes ran" without breaking on a style edit.
