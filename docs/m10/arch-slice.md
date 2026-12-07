# SLICE: architect rulings on A1–A6

Task SLICE, pre-code. Inputs: [slice-plan.md](slice-plan.md) §8, [research-2026-11-27-slice.md](../research-2026-11-27-slice.md),
ADR-0024, ADR-0026, ADR-0027, ADR-0036, D043/D046 ([arch-k4e-peer-shape.md](arch-k4e-peer-shape.md)). The rulings
that change a standing decision (A3: ADR-0025 group 5 item 3; A6: ADR-0026 "Migration") are recorded in
[ADR-0037](../adr/0037-the-slice-select-sleeps-on-one-node-and-run-once-shares-the-mount-until-k8.md).

Code read: `gui/src/element.rs:786-870` (`Positioning`, `Deferred`), `:1232` (`member`), `:1852` (`Div::layer`),
`:1877` (`dormant`); `gui/src/layout/write.rs:240-380` (the layer loop: a layer inherits its declarer's dormancy,
`Over` resolved by key, `LayerMemo`); `gui/src/layout/layers.rs:35-60`; `gui/src/layer.rs:380-420` (`entry_of`: a
stack entry only for `frame.shown(i)`); `gui/src/members.rs:1-60` (lists refilled per layout pass, dormant members
kept); `gui/src/component.rs:2344`, `:2500`, `:2752` (control nodes are `Element::Component` with `control` set,
expanded by the same expander as old components); `primitives/src/select.rs:83-85`, `:696-790`;
`shadcn/src/select.rs:378-477`, `:594-675`; `primitives/src/presence.rs:1-70`; `shadcn/src/table.rs:57-75`;
`shadcn/src/combobox.rs:20-303`.

## A1. Select open and close: one retained node, no new layer API

**Ruling.** The select's content is **always declared as a `Deferred` layer** held by its declarer (D043), and open
and closed are **dormancy of the layer's root**, bound to `open`. There is no "is it a layer" binding, and no
always-mounted registry (option (b) rejected: two instances per option breaks reka's same-instance rule and the
`PROBES == (3, 0)` test).

- Closed: the layer root is dormant. It is laid out, so its options join `Members` (dormant members are kept,
  `members.rs:8`); it is not painted, hit, focused or read; `layer.rs:415` already gives a non-shown region no stack
  entry, so no dismissal and no focus scope.
- A dormant held layer is **laid out but not placed** (no anchor read, no `LayerMemo` churn while the trigger moves).
  It is placed when it wakes.
- **A sleeping layer takes its place in the stack when it wakes**, not when declared: its `HeldLayer.opened` is
  taken at the wake. Otherwise a select declared at page load would paint under a popover opened later. This is the
  one new contract on held layers.
- Placement is a binding (A2). Re-placement (the up button arriving in item-aligned mode, `P/select.rs:761-790`)
  is a signal the positioning closure reads, so it re-places that layer and lays out nothing else. No render.

**Why.** Every guarantee needed exists already: held layers keep identity across their declarer's patches (D043),
dormancy keeps members, and the stack skips non-shown regions. Moving one node between the in-flow list and the
held-layer list, which a bound "is it a layer" flag would need, crosses the two lists that D043 keeps apart. That is
the alias D039 had. Reka needs a `DocumentFragment` teleport for the same effect (`SelectContent.vue:37-44`).

**Revisit when** a dormant held layer's layout shows in a profile (10 000 options closed), or another overlay must
switch between in-flow and floating with one identity.

## A2. `Positioning::Over` takes node handles

**Ruling.** Yes. `Positioning::Over { part: NodeRef, anchor_part: NodeRef, direction, min_height }`. A `Deferred`'s
positioning takes `impl IntoValue<Positioning>` (K4b's rule for every element attribute). It is a layout-phase
binding, and a change re-places that layer only (the memo already compares `positioning`).

- Each option mints a `NodeRef` for its text in its own mount. The select keeps them by option key (`while_mounted`).
  The select's positioning closure returns `Over { part: refs[anchor()], … }`, so the anchor moves by a binding, never
  by a moved key. Reka's stale `selectedItem` (`SelectContentImpl.vue:254-280`) cannot happen.
- The trigger's value part is a `NodeRef` made in the select's body (replaces `value_key()`).
- Resolution is by a walk inside the layer and inside the declarer, as `bounds_by_key` walks today. That keeps
  identity domains right by construction (a cold tree finds its own node), with no tree-wide index. A missing
  `part` or `anchor_part` places against the anchor, as now, and makes a debug report (research §5).
- `Deferred::anchor_part` and `tab_after` (popover, navigation menu) keep `ElementKey` until their S8 family moves
  them to `NodeRef`. K8 deletes the `ElementKey` forms. No other caller of `Over` exists (`shadcn/src/select.rs:470`,
  `primitives/tests/select_lists.rs:857`).

**Revisit when** a placement walk shows in a profile (a large item-aligned list re-placed each frame). Then index
`NodeRef → node` per layout tree at patch time.

## A3. The overlay for "close then reopen while exiting": both

**Ruling.** Both variants run, and each proves a different mechanism.

- **(a) Select gains an exit, which shadcn-vue has** (`data-[state=closed]:animate-out`, reka's
  `SelectExitAnimation.browser.test.ts:145`). This needs a gui contract: **dormancy with presence**. Proposed name
  `Div::awake(impl IntoValue<bool>)`, final name agreed with performance-dx-lead (api-dx).
  - On false, the node leaves the stack, focus scopes, hit testing and a11y at once. Its focus goes back as K4d's
    "focus returns as the exit begins" says.
  - Its exit animation plays. It becomes dormant when the exit ends.
  - On true, it wakes and its entry animation plays every time, as today's `popper(…)` wrapping does on each open.
  - True again before the exit ends: it enters from the exit's progress. It is the same node, so revival is
    trivial.
  - Plain `dormant` (carousel slides) and kept-mounted `Presence::Kept` (`forceMount`: hidden at once, entry once)
    are unchanged. `primitives::Presence` gains this third closed form for select only.
  - This supersedes ADR-0025 group 5 item 3 ("closing plays no exit") and `P/select.rs:83-85` (ADR-0037).
- **(b) Tabs panel, through K4d's leaving list**, with an **open select inside panel a**. The test changes the
  controlled value by code (the select is modal, so a click cannot). Panel a leaves, and its select's layer and
  focus scope close as the exit begins. At half the exit, the value goes back to a. Assert:
  - the same instances;
  - the select's layer and focus scope reopen;
  - one stack entry;
  - no auto-focus re-run.
  This is ADR-0026's acceptance ("its layers and its focus scopes reopen; one layer entry") on a real overlay. A
  panel alone, with no layer, would not test it.

**Chrome verdict.** An exit changes no still frame, and the entry on each open is kept, so `select` (70.8–72.8) must
not move. Any shift is a bug. If a still frame does change, record it in `better.tsv`.

**Amend plan class-15 row `a_closing_select_with_an_exit_runs_no_user_code`.** The options stay live members during
the exit, so their bindings do run (the trigger's label follows a label edit). What must not run: hover and press
handlers, the scroll-step timer (stopped at close), typeahead into the closing list, and dismiss answers.

**Revisit when** another kept overlay (navigation-menu viewport, `forceMount` dialogs) needs exit-then-sleep. Then
`awake` is the general form and `Presence::Kept` may fold into it.

## A4. Member values that change after mount: a bound member value

**Ruling.** Use neither of the two as asked. `Div::member(list, value: impl IntoValue<T, M>)`.
- A fixed value works as today.
- A closure is a **binding of that node in the layout phase**. Its last result is kept on the node and is what
  joins the list at the next pass.
- A change re-runs that one binding and marks the list. The list publishes once at the end of the pass and
  `on_laid_out` runs once. No geometry is laid out again.
- `primitives::Item` stays plain data (`active`, `availability`, `label` as values). The closure computes it.

**Why.**
- *Consistency.* A handler walks `Members` as it was laid out with the frame on screen, which is ADR-0013's
  contract. With `Item` holding signals, a key press would read a label the screen does not show yet.
- *Disposal.* No reader reaches cells of a disposed or frozen scope. A published list outlives the commit that
  unmounts its member until the next pass (`members.rs`).
- *Panics.* A panicking label closure is a panicking binding, contained by K4b's rule (class 1,
  `a_panicking_option_label_binding_keeps_the_others`). It does not unwind a key handler.
- *One rule.* Every element attribute takes a value or a closure (K4b).

**Cost.** One binding per member at mount. A value change costs one binding run plus the refill every pass already
pays. Consult performance-dx-lead (D2): `mounting_n_options_rebuilds_the_known_list_once` and a label-edit case at
1 000 and 10 000 options.

**Revisit when** a list's refill per value change shows in a profile at display rate. Then patch the published slot
in place, keyed by member.

## A5. The virtual-list page

**Ruling (architecture).**
- Use the **command page**. It is the only docs page on the render-path window (`S/command.rs:403`
  `virtual_list_in`). It also has the contracts the slice must prove:
  - an active row that stays pinned;
  - a filter that inserts, removes and moves rows;
  - keyboard and a11y over the window.
  `table_body_virtual` has no docs page, and `message_scroller` is anchored chat, a different contract.
- **Rows use the free `virtual_each` form, with no `Lay` and no second pass.** ADR-0027 ("Control functions under a
  typed container") already decides this: a windowed list's rows are island roots. The list's type fixes their limits
  (cross axis `Exact`, main axis `Unbounded`). So L2 does not gate the page.
- **`Lay` for tabs and select arrives with K6 on the slice** (`l.trigger`, `r.each` of items). ADR-0027 names K6's
  typed parts as the place for it. So K6 depends on L2, and the slice (wave 2) uses the free `each` under CSS
  containers.
- **Rejected:** a legacy copy of the command list kept for combobox. Two implementations of one contract would drift.

**Scope question for the product-manager** (not decided here). `S/command.rs` is shared with combobox
(`combobox.rs:20`, `:139`, `:276`, `:303`). tags-input reaches it through combobox. Two options:
- **(i)** Move `command` only. Combobox and tags-input stay old, and their call sites pass signals or closures to the
  run-once command. A run-once tree sits inside an old one with nothing new (ADR-0026). Their verdict pages
  (combobox 64.3–70.6, tags-input) and bench rows join the slice's no-regression set.
- **(ii)** Also move combobox and tags-input fully in the slice.

Both are sound architecturally. (i) is the smaller slice. (ii) removes two more families from S8.

## A6. `legacy(element)` is not built

**Ruling.** Do not build `legacy(element)`. Before K8, run-once code and old components share **one mount
algorithm**. Control nodes are `Element::Component` with `control` set (`component.rs:2344`, `:2500`, `:2752`), and
the old expander mounts them. Old components inside `show`/`each` rows and kept panels already run under:
- K4a's structural referee;
- K4e's identity referee;
- the cold check.
Context is one table on the scope chain (K4a).

All three things the ADR gave the boundary therefore already hold for any mix:
- context crossing;
- referee opacity;
- a cold build by the old path.

A marker would buy no guarantee. After K8 there is no old path, so the node would have nothing to bound at any point.

- The docs demo wrapper (`D/docs/component.rs:237-245`) becomes a run-once function with run-once tabs. Each page's
  demo is placed directly as a panel's child. That is the "legacy demos inside run-once tabs" shape ADR-0026 asks for,
  without the node.
- K8's gate stays mechanical without `legacy`: run-once bodies are written through the new run-once API, so "zero
  callers of `component(props, setup)`, `Part`, `on_updated`" counts only old code.
- **Rule at the boundary.** A run-once description inside an old render is built in that component's setup
  (ADR-0026). It must not be rebuilt by the render: old props `()` compare equal and the new description would be
  ignored. The slice's demo pages move to built-once (plan step 5).
- **Rule for whoever builds the body-read diagnostic.** Body context ends where the expander enters an old
  component's setup or render.

**Revisit when** a task before K8 gives run-once bodies a mount of their own, separate from the expander (for
example the boxed-body cost in ADR-0026 "Revisit when", or the body-read diagnostic needing it). Build
`legacy(element)` then, as ADR-0026 first described.

## The missing gui APIs: owner and gate

All are SLICE step 2 (gui). Every one touches a path K4d or K4e holds (`guard.py status`):
- K4d: `component.rs`, `members.rs`, `reactive/*`;
- K4e: `element.rs`, `layout/*`, `layer.rs`, `motion.rs`, `value.rs`.

So none starts until both release their claims. Step 1 (failure-class tests and acceptance scenarios in new files
`crates/primitives/tests/slice.rs` and `crates/shadcn/tests/slice.rs`) can start now.

| API | Ruling | Owner | Waits for |
| --- | --- | --- | --- |
| Run-once `use_model(bind) -> UseModel<T>` (`component.rs:517`, `:553`) | Beside the old one, in a run-once module with the run-once `component(body)`. K8 re-exports both at the root and deletes the old. Module name agreed with performance-dx-lead (api-dx) | SLICE step 2 | K4d (`component.rs`) |
| `legacy(element)` | Not built (A6) | none | n/a |
| Changeable member values (`element.rs:1232`) | `member(list, impl IntoValue<T>)`, layout-phase binding (A4) | SLICE step 2 | K4e (`element.rs`, `layout`), K4d (`members.rs`) |
| A layer bound to a node | No new layer API. Always-declared `Deferred` + `awake` (dormancy with presence) + held layer's `opened` taken at wake (A1, A3) | SLICE step 2 | K4e (`element.rs`, `layout/write.rs`, `layer.rs`, `motion.rs`) |
| Node-handle positioning | `Over { part: NodeRef, anchor_part: NodeRef }`, `Deferred` positioning as `IntoValue` (A2) | SLICE step 2 | K4e (`element.rs`, `layout/write.rs`, `layers.rs`) |

## Plan changes (slice-plan.md)

1. **Step 2 list.**
   - Drop `legacy(element)`.
   - Add the run-once module (`component(body)`, `use_model(bind)`).
   - "Bound layer on one retained node" becomes `awake` + wake-ordered held layers + `Deferred` positioning as a
     binding.
   - "Bound member value" is `member(list, impl IntoValue<T>)`.
2. **Step 5.** The docs wrapper is run-once tabs with each demo placed directly in its panel. No `legacy(…)`.
3. **§3, class 15.** Amend the select row as A3 says: bindings of live options run, handlers and timers do not.
   Add class-8 test `a_sleeping_select_woken_after_a_popover_paints_above_it` (wake order) and class-10 test
   `an_item_aligned_select_reopened_after_its_anchor_option_changed_lines_up_the_new_one`.
4. **§4, acceptance 4.** Both variants. (b) holds an open select in panel a and asserts its layer and focus scope
   reopen with one stack entry.
5. **§7.**
   - L2 does not gate the slice: virtual rows are free-form (ADR-0027), and `Lay` on tabs and select is K6's.
   - Add plan dependency **K6 ← L2** (plan row K6).
   - Every gui item waits for K4d and K4e (table above).
6. **§5.** The select exit and the per-open entry must not move `select`'s still frames.
7. **A5 scope** goes to the product-manager: (i) command only, or (ii) also combobox and tags-input.
8. **AGENTS.md** M11 line updated (no `legacy` node). The ADR index gains 0037.
