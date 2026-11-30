# RELOCATE brief (issue 154, D130)

Engine lane: research note, red failure-class tests, a generator edit, Codex + Claude review, cap 3.
Sequenced after POPFIX is committed. POPFIX touches the same files (element.rs, placement.rs, layout/write.rs,
layers.rs) and reworks positioning math. This task changes layer membership and identity, so it is not part
of POPFIX.

## User-visible goal
Content can move between normal flow and a layer and back while staying mounted. Examples are a popover that
docks or undocks, a sheet that becomes inline, and a panel that floats. Its state, focus, scroll and refs
survive the move, and it never re-runs setup.

## Decision (D130, option a)
- `Positioning` gets an `InFlow` variant. `deferred(InFlow, child)` and `deferred_at(|| .., child)` with a
  bound value that can be `InFlow` lay `child` in the parent's flow as a transparent wrapper: the wrapper
  takes the child's slot and box, as if the child stood there itself. Any other value lifts the child onto a
  layer, as today.
- The node stays at one place in the tree. A mode change does not touch identity. It changes only layer
  membership (paint order, hit order, the focus scope and dismiss stack, a11y order) and positioning.
- Invariant owner: the layout engine, for the in-flow/layer membership of a `Deferred` node. The layer stack
  remains the engine's (ADR-0024).

## Contract points
1. **Mode is a tracked read.** The `InFlow` versus layer mode is read tracked for the `Deferred` node's
   layout phase, and its change invalidates the parent's layout and the layer list. Only the placement
   within a layer stays an untracked read each pass, as it is now. Reading the mode only when a layer is
   placed would be class 10: while the node is in flow nothing reads the closure, so it never returns to a
   layer.
2. **Identity (class 8).** Across every flip, these stay the same: the node id, the AccessKit id, `NodeRef`s,
   `ScrollHandle` offsets, focus, and the layer id. Derive the layer id from the `Deferred` node. Do not
   allocate a fresh one on each entry; K4e had a layer that got a new id when its anchor returned.
3. **Nesting (class 7).** The rules above must hold in each of these places: as a component root, inside
   `show`/`each`/`dynamic_view`, inside another layer, under a hidden ancestor, and with a `deferred_at`
   inside the in-flow content.
4. **Focus and dismiss.** A focused node inside keeps focus through a flip. Entering a layer registers its
   scope and dismiss entry. Returning to flow removes them and does not fire dismiss or any exit presence:
   a flip is not a close.
5. **Cold check.** A cold rebuild from the current mode must match the live frame after every flip.

## Tests (red first)
- Port `components.rs content_moved_onto_a_layer_and_back_keeps_its_instances` to run-once with
  `deferred_at(move || if floating.get() { Fill } else { InFlow }, content)`. It must pass plain and with
  `GUI_COLD_CHECK=1`, with setups and unmounts unchanged.
- Add one test per touched class: 7 (each nesting case above), 8 (ids and focus survive four flips), and
  10 (a flip from in flow back to a layer, driven only by the bound value).
- Add a `-MEASURE` harness line so that flips show zero setups, unmounts and bindings.

## Generator
Extend the structure and identity generator with a "flip a deferred between `InFlow` and a layer" edit. Its
referee judges each step against a cold rebuild.

## Not chosen
- (b) Movable content, as in Compose
  `references/androidx/compose/runtime/runtime/src/commonMain/kotlin/androidx/compose/runtime/MovableContent.kt:39`
  and `MovableContentState` at :303-315. It solves moving state between *different tree parents*. Here the
  parent never changes; only the layer does. Revisit it if a real app needs to move a live subtree between
  parents, for example dragging a panel between docks.
- (c) Remounting on the move. That breaks "no remount that loses state", and the overlay and menu families
  need this contract.
- Prior art for (a): Vue's Teleport `disabled` toggles between the main view and the target without
  remounting (`references/vue-minor/packages/runtime-vapor/src/components/Teleport.ts:158-167`, `:414`;
  tests at `__tests__/components/Teleport.spec.ts:315`). React portals keep state only while the portal
  element itself stays, and they have no in-flow mode.
