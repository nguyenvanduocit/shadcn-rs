# 0037. The slice's select sleeps on one node, and run-once shares the mount until K8

Status: accepted 2026-11-27 (architect, SLICE design step; D-number in `docs/decisions.tsv`). Supersedes ADR-0025
group 5 item 3 ("closing a select plays no exit"). Supersedes ADR-0026 "Migration", bullet "One boundary node:
`legacy(element)`", and the matching AGENTS.md line. Amends ADR-0024 (a sleeping layer's place in the stack) and
ADR-0026 "Acceptance scenarios" (the overlay scenario runs twice). Rulings in full:
[docs/m10/arch-slice.md](../m10/arch-slice.md).

## Context

The M11 slice moves tabs, select and one virtual-list page onto the run-once model. Two standing decisions did not
survive contact with the code:

- **Select open and close.** Today a render chooses between a dormant in-flow node and a `deferred` layer
  (`shadcn/src/select.rs:438-477`). That is a structure change that run-once cannot make without remounting every
  option. Select also plays no exit (`primitives/src/select.rs:83-85`), while shadcn-vue animates its content out
  (`data-[state=closed]:animate-out`, reka `SelectExitAnimation.browser.test.ts:145`).
- **`legacy(element)`.** ADR-0026 made it the one boundary node between the two component models. As built by K4a,
  control nodes are `Element::Component` with `control` set, mounted by the old expander (`gui/src/component.rs:2344`,
  `:2500`, `:2752`). So before K8 there is one mount algorithm for both models, and after K8 there is no old model.

## Decision

1. **A select's content is always a held `Deferred` layer.** Closed is dormancy of its root:
   - laid out, so options stay members (`members.rs:8`), but not placed;
   - not painted, hit, focused or read;
   - no stack entry (`layer.rs:415`).

   A sleeping held layer takes its `opened` order when it wakes, so it opens above layers opened while it slept.
2. **Dormancy with presence, `Div::awake(impl IntoValue<bool>)`.** The name is to be agreed with
   performance-dx-lead.
   - False: the node leaves the stack, focus scopes, hit testing and accessibility at once, and focus returns as the
     exit begins. Its exit animation plays, then it is dormant.
   - True: it wakes and plays its entry animation.
   - True again during the exit: it enters from the exit's progress.

   Plain `dormant` and `Presence::Kept` (forceMount) are unchanged.
3. **`Positioning::Over` names nodes by `NodeRef`**, and a `Deferred`'s positioning is `impl IntoValue<Positioning>`,
   a layout-phase binding that re-places only its layer. `anchor_part` and `tab_after` keep `ElementKey` until their
   S8 families. K8 deletes the key forms.
   Amendment (POPFIX, 2026-11-30). Resolve an alignment reference in the current
   declaring subtree or the current layer, respectively. If the anchor part
   has left, align against the declarer's anchor box. If the layer part has
   left, align a zero-sized box at the layer's origin. The layer stays open.
   Amendment (D132, 2026-11-30). A `NodeRef` is a name the caller owns, not an engine id. It names the node
   that carries it in the current frame, as React's `ref.current`, an ARIA IDREF and Compose's
   `FocusRequester` do. A ref the caller attaches to a new mount (an owner-issued ref given to a child inside
   `show`, the select's `value_part`) resolves to that mount at once. The engine never recycles a ref
   (`unique_id`), so a ref names a replacement only when caller code attached it there, and that is not a
   stale handle (class 8 is about engine ids). A node that is leaving (its exit playing) answers no ref. Two
   live nodes carrying one ref is a misuse that is reported once; layout and accessibility both take the
   first in tree order. A bound positioning runs under a phase tracker of the layer root (`need::PLACE`),
   not untracked, so a signal it reads re-places that layer alone and schedules a frame.
4. **`Div::member(list, impl IntoValue<T>)`.** A closure is a layout-phase binding of the member node. Its last value
   joins the list, and a change marks the list without laying out geometry again. Published lists stay snapshots of
   the laid-out frame.
5. **No `legacy(element)`.**
   - Old and run-once descriptions mix under the one expander until K8. Context, the referees and the cold build
     already cover any mix.
   - Run-once bodies use a run-once module (`component(body)`, `use_model(bind)`) beside the old API. K8 re-exports
     it and deletes the old, so K8's gate counts old callers alone.
   - A run-once description inside an old render is built in its setup.
6. **The overlay acceptance scenario runs twice:**
   - on the select, through (2);
   - on a tabs panel leaving through K4d, with an open select inside, whose layer and focus scope must reopen with
     one stack entry.

## Alternatives rejected

- **An always-mounted option registry plus `show(open, popup)`.** It makes two instances per option, against reka's
  same-instance rule and the existing `PROBES == (3, 0)` test.
- **A bound "is it a layer" flag on one node.** It moves a node between its declarer's in-flow list and held-layer list,
  the alias D039 had and D043 removed.
- **`Item` holding signals.** A handler would read values the screen does not show yet, and cells of disposed or frozen
  scopes. A label panic would unwind a key handler instead of being contained as a binding.
- **Running the overlay scenario on a tabs panel alone.** A panel has no layer, so it would not test "layers reopen,
  one entry".
- **Building `legacy(element)` as a marker.** It buys no guarantee while one expander mounts both models.

## Consequences

- The gui work (run-once module, `awake`, wake-ordered held layers, `Over` by `NodeRef`, bound `positioning` and
  `member`) is SLICE step 2. It touches paths K4d and K4e hold, so it starts after both release them.
- The `select` verdict must not move: the exit changes no still frame, and the entry still plays on every open.
- K6 depends on L2: `Lay` reaches tabs and select through K6's typed parts. The virtual page's rows are free-form
  (ADR-0027).

## Revisit when

- Before K8, run-once bodies get a mount of their own outside the expander. Then build `legacy(element)` as ADR-0026
  first described.
- A dormant held layer's layout, a placement walk for `NodeRef`, or a list refill per member value change shows in a
  profile.
- Another kept overlay needs exit-then-sleep. Then `awake` becomes the general closed form and `Presence::Kept` may
  fold into it.
