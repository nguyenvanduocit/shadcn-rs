# GUI-RESTYLE: a parent's restyle is a tracked write on the child's style (architect, issue 208)

Goal: a reactive `restyle` follows its signal on a mounted fixed node, bound node or component root, with no
remount or focus loss. Owner: the node's `StyleBinding` (gui/src/layout/binding.rs). Workload: one toggle, any N.

## Rule
1. API: `Element::restyle(Fn(Style) -> Style)` keeps its signature and is always tracked (no `restyle_when`).
2. Mechanism: `Bindings::restyle` (value.rs:1051) never returns false. With no ops, it creates the list and
   pushes the `Kind::Restyle` op. `Element::restyle` (element.rs:1086) never calls `f` at build. The existing
   replay tracker in `StyleBinding::get` (binding.rs:739) is then the only place the closure runs.
3. Order: a Restyle op goes after every write the node holds when it is placed, and no later write owns it
   (`owned`, value.rs:1067). A child's bound write replays its mount at its own index. The parent's closure then
   runs over the result, so the parent wins on the fields it writes and passes the rest through. Nested places
   compose inner first (the `fallthrough` chain, component.rs).
4. Phase: the read marks only the style resolve of that one node (`tracker(&self.mark)`). Layout is dirtied by
   the style diff, through the LAY-DIRTY index, not by the read. Paint follows the same way.
5. Component roots: `fall_through` (component.rs:2996) only attaches the op to the root and never calls `f`.
   The parent's read never re-renders or remounts the component. A kept output keeps the op `Rc` and its
   tracker. A rebuilt output gets a new op and rebinds on the same retained node.
6. Count: a replay woken by its tracker calls `count_binding()` once; one caused by changed ops or base counts
   nothing. Mount counts of static-restyle pages (carousel, button_group, sonner) must not rise.

## Failure classes (red tests first, gui crate, plain and `GUI_COLD_CHECK=1`)
- 1 Panic: in a turn, the node keeps its last style; `HeldNode` holds the replay output (today `held()` covers
  bound writes only) and a cold build reuses it. A first-run panic writes nothing. 2: a write in it faults.
- 3 and 19 Disposal: the parent's owner is disposed while a toggle is queued in the same turn. No replay runs on
  the dead node, no count, no fault. The tracker drops with the node and when the op leaves the list.
- 6 Mixed setters: the child sets width fixed, then bound, then `style_mut`; the parent restyles twice.
  The parent wins every time.
- 7 Nesting: a component whose root is a component; a text node; a layer (left as it is).
- 9 Introduced later: a closure that reads nothing at mount and then reads `b` behind `a`, so dependencies change.
  A restyle placed on an already mounted node that had no bindings.
- 12 Cold isolation: a cold build runs its own replay and never marks the live tracker.
- 15 Frozen: a leaving row (`Holding::held`) with only a Restyle op must not run the closure. Today the frozen
  check is asked only at the first bound write (binding.rs:686). This test is red now.
- 18 Read once: the issue's repro (`flow_form::field_parts_follow_validation_text_and_orientation_in_place`).
- Measure (`tools/measures.txt` harness): one toggle = `bindings` 1, `setups` 0, `unmounts` 0; steady frame 0.

## Generator edit: structure area
Extend `RandomTree` (crates/gui/src/testing.rs:510) and `tests/seeded.rs`. Some nodes and component roots get a
parent restyle that reads a per-tree seeded signal and writes width or padding. Some of those nodes are fixed
and some have bound width. `mutate` gains a "toggle restyle signal" step. The existing cold referee judges every
step. Broken variant: the old eager `restyle` on fixed nodes must fail the generator.

## Peers and alternatives
- Compose tracks each node's measure-block reads (androidx/.../node/OwnerSnapshotObserver.kt:112,
  MeasurePassDelegate.kt:465, layout/LayoutModifier.kt:252). Leptos: one RenderEffect per closure attribute
  (leptos/tachys/src/reactive_graph/mod.rs:376). Vue re-renders to re-merge (componentRenderUtils.ts:164-178).
- Rejected: `restyle_when` (keeps the footgun), re-rendering (a remount), build-time probe (runs user code twice,
  misses later deps). Revisit if static-restyle mount counts rise: drop a tracker that read nothing.
