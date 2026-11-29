# K4e round 3: the peer shape (architect design, D039 revisit)

Inputs:
- `docs/m10/arch-k4e-identity.md`: ruling D039 and its revisit condition.
- `docs/m10/k4e-progress.txt`, the end section ("D039 takeover").
- Code: `layout/identity.rs`, `patch.rs`, `write.rs`, `mod.rs`, `layers.rs`, `place.rs`, `referee.rs`,
  `referee/tests.rs`, `element.rs:921-939` and `motion.rs` (`left`, `finish`, `splice`).

## Why the revisit condition is met

D039 named one more identity hole in `Waiting` as the trigger. The referee found one:
`a_child_wrapped_in_a_layer_is_a_new_node_hidden_or_shown`, which fails 10 of 24 seeds.

The cause is structural, not a missing case:
- A hidden in-flow child's waiting record has path `P/seg` and parent `p`.
- A layer declared by the same node for the same content gets the same path (`Element::seg` places a `Deferred`
  as its content, `element.rs:926`). Its `declared_by` is also `p` (`write.rs:280-281`).
- `take_id` (`identity.rs:212-251`) keys on (path, parent, evidence), so it cannot tell the two apart.

Any key built from path and parent aliases two lists of one node: its in-flow children and its declared layers.
The peers never build that key, because neither list ever leaves the parent.

## Goal, invariant, owner, workload

**User-visible goal.** A node keeps its identity while it is declared, and only then:
- Its focus, scroll offset, AccessKit id, interaction flags and motion state survive hiding, wrapping, keyed moves
  and a panicking pass.
- A node that is removed, replaced, re-parented or wrapped in a layer starts fresh.

**Invariant.** "The retained tree is the identity." An id belongs to a retained node that sits in one *home*:
- its parent's in-flow children;
- its parent's offstage children;
- its declaring node's held layers;
- the window-root slot.

There is no second structure from which an id can come back. Correspondence happens in one place: a parent matches
new elements only against its own retained children, and a declarer matches only against its own held layers. Both
match by segment and `stands_for`.

**Owner.**
- `layout/patch.rs` reconciles in-flow and offstage children.
- `layout/write.rs` reconciles held layers.
- `layout/mod.rs` owns release and repair.
- The referee (`layout/referee.rs`) checks the invariant from outside.

**Target workload.**
- Tabs, popovers, sidebars and OTP inputs with `display: none` content: hundreds of hidden subtrees of 10 to 1,000
  nodes each.
- Nested layers: menus in dialogs, up to 4 deep.
- Panics in bindings.
- Million-row lists are windowed (K4c), not hidden, so they are not this workload.

## Peer evidence (what we adopt, and where we differ)

- **Flutter `Offstage`.** The element and the render object stay. `RenderOffstage` skips paint, hit testing and
  semantics, but it still lays the child out (`references/flutter/packages/flutter/lib/src/rendering/proxy_box.dart:3856-3890`;
  widget at `widgets/basic.dart:3637`). An overlay child is an element *of the declaring element*
  (`_OverlayPortalElement`, `widgets/overlay.dart:2422-2445`).
- **Vue `v-show`.** It only sets `display`; the vnode and the element stay and keep being patched
  (`references/vuejs/packages/runtime-dom/src/directives/vShow.ts:12-30`). Teleport content is patched as a child of
  the Teleport vnode (`runtime-core/src/components/Teleport.ts:204-222`).
- **Chrome.**
  - `display: none` keeps the DOM node (identity and state) and makes no layout object, so there is no layout,
    paint, hit testing or accessibility.
  - `content-visibility: hidden` keeps layout state and lets dirty bits stay set under a locked subtree without
    doing the work (`references/chromium/third_party/blink/renderer/core/layout/layout_object.h:521-534`,
    `ChildLayoutBlockedByDisplayLock` / `ChildPaintBlockedByDisplayLock` at :3352-3364).

**What we take.**
- From Vue and Flutter: identity, and structural reconciliation of hidden content when its element changes.
- From Chrome `display: none`: no layout and no frame node.
- From Chrome `content-visibility`: binding marks inside hidden content wait until it is shown.

**Where we differ from Flutter.** We do not lay out offstage children. Offstage children must not cost layout.

## 1. Hidden subtrees stay retained

**Data.**
- `engine::Node` gains `pub offstage: Vec<Node>`: the parent's retained children whose own resolve says
  `display: none`, in declared order. No layout algorithm reads it. The engine's child walks, `count` and inline
  objects see `children` only, as today.
- Debug test: a layout of a node with `offstage` children equals the same node's layout with `offstage` emptied.
- `Extra` gains `offstage: bool`, meaning its own last resolve gave `display: none`.

**Resolve.**
- `resolve_own` no longer returns `None` at `Display::None` (`patch.rs:539`). It resolves fully and returns
  `Resolved { hidden: true, .. }`. Its attributes, style, content and behaviour are kept, so reveal needs no
  rebuild.
- When hidden it skips three things:
  - `motion.sample`, so no wake, no compositor curves, and no mount animation until shown;
  - setting `need::VISIT`;
  - motion's busy re-mark (`patch.rs:264`).
- `patch` stores `element`, `inherit` and `layer` as it does for a shown node. A hidden node is therefore `same` on
  the next pass and costs nothing.

**`patch` returns `Option<Change>`, where `None` now means "resolved hidden", not "gone".** Callers move the node
between `children` and `offstage` and never release it:
- `patch_children` slow path:
  - `old` is `children` and `offstage` together.
  - The `(seg, kind)` index covers both lists.
  - Output goes to two vectors, `out` and `off`, each in declared order.
- `patch_children` fast path:
  - Merge greedily in declared order: each kid is the next node of `children` or else the next node of `offstage`,
    by `stands_for` and segment, and both lists must end together.
  - A flip in either direction rebuilds both lists in one pass and sets `structure`.
  - This removes the H5 churn: a parent with hidden kids no longer fails `same` (`patch.rs:966-978`) and no longer
    rebuilds them.
- `walk`: the same merge, matching by `ptr_eq` at each list's cursor. It never `break`s (see §4).
- `renew_layer` / root: keep the node in its home with `offstage` set.

**Under an offstage node (dormant).**
- **Structure is reconciled eagerly, as Vue does.** When an element changes, `patch` resolves and reconciles
  children as for a shown node:
  - a kid removed while hidden is released;
  - a kid re-declared later is a new node (referee C);
  - a component replaced while hidden is new on reveal.
- **Binding marks wait.**
  - `mark()` (`mod.rs:1166`) stops after it sets `below` on the first offstage node above the marked one.
  - `sum_below` takes `own & RESOLVE` from an offstage child and nothing else: not its `below`, not `VISIT`.
  - So the ancestors of a hidden subtree carry only the hidden root's own display binding. A dirty dormant node is
    not walked.
  - On reveal, the walk finds the waiting bits and resolves exactly the marked nodes. Changed inherit is caught by
    `patch`'s existing `inherit` comparison.
- **A `patch` call inside a dormant subtree whose element is `ptr_eq`, `inherit` and `layer` unchanged returns at
  once, even if marked.** `patch`, `patch_children` and `walk` take a `dormant: bool` for this.

**What "hidden" skips.**
- Layout: the node is not in `children`.
- Placing: no `FrameNode`, so no paint, no hit testing and no accessibility exposure. All of them read the frame.
- Motion sampling: none.
- Lists joining.
- Text-field claims.

**What "hidden" keeps.**
- `Extra`, `NodeId` and `by_id` / `by_path` / `by_focus` entries.
- Trackers, interaction handle and scroll state (keyed by `NodeId`).
- Its layout cache.
- Its AccessKit id. The id is derived from `NodeId`, so on reveal the same id is published again.

**The trackers stay on the node.** Today `hide()` (`patch.rs:347-403`) moves them onto the parent through
`Extra::hidden`, `hidden_waits` and `hidden_mark`, plus the `bound_inside` filter. That all goes. A hidden node's
own display binding marks the node itself, and the mark reaches the parent through the offstage-child rule.
Class 10 (a node hidden by its own binding comes back) holds by construction.

**Frame-index validity rule.** An `Extra.index` is a frame index only when `frame.nodes[index].id == ex.id`. This is
already the pattern in `layers.rs:47-50`.
- `join_lists` (`write.rs:500`) and every other index-based read apply this check, so a stale index left by a
  hidden node never names another node.
- `claim_fields` (`field.rs:34`): a claim held by a node not placed in this frame yields to a placed claimant. A
  hidden text field never trips the "shown by two fields" assertion.

**Focus, hover and press.** These read the frame, so a node that goes offstage loses focus as a removed one does
(ADR-0024). It does not get focus back on reveal (Chrome blurs on `display: none`). Its interaction flags are
rewritten as it resolves on reveal.

**Motion.**
- Hiding a node starts no exit. Exits belong to leaving the tree (the module doc of `motion.rs`, and
  `primitives::presence`: a kept part "does not leave the tree"). Today `release_as(hidden)` pushed hidden motion
  nodes into `released`, so hiding started an exit; that behaviour goes.
- A hidden subtree's motion state is kept and not sampled, so it wakes nothing.
- On reveal, sampling resumes by the frame clock: a transition that ended while hidden shows its end, and a loop
  continues in phase. This is a deliberate `content-visibility` rule, not `display: none`'s restart. The engineer
  greps the tests for any that assert an exit on `display: none`; such a test moves to `Presence`.

**The window root and layer roots.**
- A hidden window root stays in `self.root` with `offstage` set, and the frame is empty.
- A hidden layer root stays in its held layer (§2) and gets no frame layer.

## 2. A layer is held by the node that declares it

**Data.**
- `Extra` gains `layers: Vec<HeldLayer>` with `HeldLayer { seg: PathSeg, node: Node, opened: u64, memo: Option<LayerMemo> }`,
  in declared order.
- The global `LayoutTree.layers: Vec<LayerRoot>` and `layer_paths` are removed.
- A per-pass `placed_layers: Vec<(u32 /*declarer slot*/, NodeId /*root id*/)>` keeps this pass's paint order.
- The previous pass's root ids in order replace `layer_paths` for the `moved_in_order` check (`write.rs:316`).

**Identity.**
- A `Deferred` kid's segment is its content's segment (`element.rs:926`, unchanged).
- A held layer is matched only among its declarer's held layers, by segment and `stands_for(content)`.
- In-flow children and held layers are separate lists of the same node, so the alias is gone by construction. This
  covers the repro, H2 (a layer keyed like a sibling) and the generator's B class.
- A layer root's `NodePath` may still equal a sibling's. A path is no longer identity, and no layer lookup uses it:
  - `LayerTodo` carries the declarer's slot (`u32`) and the segment instead of `anchor: NodePath`;
  - `placed_at`, `bounds_at` and `shown_at` take the declarer's slot, plus the frame-index validity rule above.

**Declaration and lifetime.**
- **Declaring.** Whenever a node's kids are reconciled (`patch_children`, both paths) or walked (`walk`):
  - each `Deferred` kid is pushed as a todo, as today;
  - in the same loop, held layers that match no `Deferred` kid of this kid list are released at once.
  - This is the layer counterpart of releasing unmatched children: the decision is local to the declarer, with no
    sweep at the end of the pass.
- **Placing.**
  - The layer loop takes todos by `opened` (`take_oldest`, read through the declarer's held layer).
  - It takes the held layer's node out of the declarer's `Extra`, patches and places it, and puts it back (§3 makes
    this unwind-safe).
  - A new layer gets `opened = self.opened + 1`.
- **Hidden declarer.** An offstage or dormant declarer is not walked, so it declares nothing this pass. Its held
  layers stay in its `Extra`, untouched and unplaced, with their ids. On reveal the walk declares them again and
  they are placed with the same ids and the same `opened`.
- **Hidden layer root** (content resolves `display: none`). The held layer stays held with its node offstage. No
  frame layer and no layer number (§4, bug 2).
- **Declarer released.** `release_nodes` releases `ex.layers` with it. It also releases `node.offstage`
  recursively, as it does `children`.
- **Nested layers.** A declarer inside a layer's content holds its own layers. They are processed later in the same
  loop, as today.
- **Marks.** A layer root's `Extra.parent` stays `NO_SLOT`, so marks in layer content stop at the layer root, as
  today. A shown declarer is walked every pass because `VISIT` is set for `Deferred` kids (existing cost), so its
  todos are pushed. A dormant declarer contributes no `VISIT` (§1).

## 3. What is deleted, and what replaces it

**Deleted.**
- `identity.rs`: `Waiting`, `Wait`, `Hold`, `Record.parent`, `take_id`, `release_as`'s parking, `settle_ids`,
  `waits_on` and `records()`.
- The `waiting` field.
- `forget`'s adoption.
- `hide()`'s tracker transfer: `Extra::hidden`, `hidden_waits`, `hidden_mark`, `bound_inside` and `rebuilt`.
- `renew_layer`'s `declared_by` parent check.
- `LayerRoot` and `layer_paths`.
- `Motion`'s `Hold::Motion` dependency.
- The test faults `skip_correspondence` and `skip_parent` in their current form (re-pointed below).
- `identity_steps` becomes a count of release and repair steps.

**Replacing `take_id`: `LayoutTree::new_id(&path, el) -> NodeId`.**
- A node that `build` makes is a new node.
- Live tree: `self.ids.mint()`.
- Cold tree: the id the live frame shows at the same derived path for the same content kind (`carried_ids`,
  unchanged, D039), else a cold id.
- It does no reuse and keeps no records. Correspondence exists only in reconciliation (`stands_for` among one
  parent's children or one declarer's held layers).

**`by_id` becomes `NodeId -> (slot, Ident { path, ev })`.** It keeps only what repair needs to rebuild an `Extra`
that a panic dropped.

**Panic: repair, not rebuild.** Adoption existed because a panicking pass dropped nodes as it unwound. The
replacement is an invariant with one owner: *a pass never leaves a retained node homeless, even while it unwinds.*
- **Homes while a pass moves nodes:**
  - `patch_children` holds `old`, `out` and `off` in a `Homes` drop guard. It patches in place in those vectors,
    never on a stack local. If the thread is panicking, `Drop` puts every node back into `node.children`.
  - `renew` / `renew_layer` take `&mut Option<Node>` and patch in place.
  - The two sites that take a node out of `self` to place it run under `engine::attempt`, and their `Err` arm puts
    the node back before `go_on()`:
    - the window root, `write.rs:169`;
    - each held layer in the layer loop.
  - This is one `catch_unwind` per root per pass, not per node.
- **The one object an unwind can drop** is an `Extra` taken out by `take_extra` (`patch.rs:232`, `place.rs:125`).
  `repair` walks the retained tree once:
  - Every reachable node whose slot is empty gets a fresh `Extra` from its `by_id` `Ident`: same id, same evidence,
    same path, `own = RESOLVE`.
  - Every `by_id` entry not reached is released and counted in `lost`. A test asserts `lost == 0`, and the debug
    build asserts it under `GUI_COLD_CHECK=1`.
  - Then the next pass runs with `force` from the root and from each held layer root. This costs O(retained nodes)
    once per panicking pass, the order of today's rebuild, with no allocations for the nodes kept.
- `forget` keeps its resets of per-pass state: marks, `mounting`, `joining`, `measured_due`, `fields`, `frame`,
  `seen` and `size`. It keeps every node. `motion.left` is told only `released`, not "everything left".

**The legacy exit ghost takes new ids.**
- The ghost is the element `Motion::splice` puts back one pass after a release with an exit.
- It is built as new nodes with `new_id`, and the released ids are freed at release.
- `Motion::sample(id, path, ..)` maps a node it has no state for to the leaving state at the same path. This is
  `Leaving.ids`, which is path-keyed already: "ghost keeps path", D025.
- The mapping is valid because `splice` drops a leaving entry whose slot is taken again *before* layout
  (`motion.rs:1354-1390`). While a leaving entry exists, its slot holds only the ghost.
- The referee already exempts ghosts from A, and new ids satisfy B and C.
- This path-mapping is legacy and confined to `motion.rs`. It goes with `splice` (§7).

**Test faults (broken variants), re-pointed:**
- (a) `skip_correspondence`: reconciliation matches by segment alone, skipping `stands_for` in `patch_children`
  and in held-layer matching.
- (b) `skip_parent`, renamed `merge_layer_lists`: held layers are matched among the declarer's in-flow and
  offstage children too. This is exactly this round's hole.
- (c) `Element::seg` `Deferred` → `Index(index)`: unchanged.
- (d) `drop_offstage`: an offstage child is released instead of retained. Replaces "hidden ids freed".
- (e) `homeless_unwind`: the `Homes` guard does not restore on panic.

## 4. The two pre-existing bugs

Both live in loops this round rewrites, but neither is identity. They are fixed first, as **step 0** on the
current shape: one small commit, a red test first for each, and no other change. That way the peer-shape work
starts from a generator whose remaining failures are identity only.

**Bug 1: `walk` drops a layer declared after a hidden sibling.**
- Cause: `walk` `break`s at the first kid past the shown children (`patch.rs:459`), so a later `Deferred` kid is
  never pushed.
- Fix: `continue`.
- The same `break` is in the fast path of `patch_children` (`patch.rs:999`). It is unreachable there under the
  `same` precondition, but it changes to `continue` too.
- Test: `a_layer_declared_after_a_hidden_sibling_stays_open` (from seeds 3, 14 and 22). It must fail on HEAD.
- Under the peer shape the merged walk keeps this property. The test stays.

**Bug 2: the layer counter is bumped before a hidden layer root is skipped.**
- Cause: `write.rs:237` bumps the counter before `renew_layer` returns `None` at :291.
- Fix: compute `next = layer + 1`, pass it to `renew_layer`, and commit `layer = next` only when the root is shown.
- Test: `a_hidden_layer_root_takes_no_layer_number`, from seed 21. It covers two layers, the first root hidden:
  - the second's `FrameNode.layer` and `Frame::path_of` / "is below" are right.
- Under the peer shape the counter is assigned only to placed layers. The test stays.

**Seeds 5, 8, 10 and 20 (untriaged cold mismatches).** Step 1, time-boxed to one sitting, on HEAD plus step 0:
- minimize each to a named test;
- classify it: identity / hidden / layer, which the peer shape is expected to absorb, or other;
- record each in `k4e-progress.txt`.

"Other" ones are fixed in this round only if their broken invariant is in `layout/`. Otherwise they become a
`guard.py issue`. None may stay unexplained at acceptance.

## 5. Cost model at the target scale

**Memory.**
- A hidden subtree holds exactly its `Node`s and `Extra`s, the size it has when shown, minus frame nodes. This is
  the Vue `v-show` and Chrome `display: none` bound.
- A held layer costs one `HeldLayer`.
- Hiding allocates nothing: the node moves between two vectors of its parent. Revealing builds nothing.
- Repeated toggling does not grow memory: arena length, `by_id` length and `ids` stay constant over 1,000 toggles.
- `Waiting`'s three hash maps go, so the retained bytes per hidden node drop.

**Per frame.**
- Zero visits for a hidden subtree, clean or dirty. Only the hidden root's own display binding can wake its parent.
- Dormant nodes are not sampled by motion, so a hidden spinner schedules no frame.

**Per change.**
- An element change inside hidden content costs what it costs shown, minus layout and placing. This is Vue's cost.
  Under run-once (K8) element changes inside hidden content disappear.
- Toggling N hidden siblings is O(N) per toggle pass, not O(N²) (class 13).

**First frame.** Content that is `display: none` from the start is now built at mount, where today it is
released. This is Vue's `v-show` cost, and the reka `forceMount` semantics that `Presence::Kept` asks for. Pages
affected: popover (`Kept`), input-otp and sidebar (collapsed icons). The bench reports their first frames
separately.

**Checks (budgets are performance-dx-lead's, consulted through the EM before merge):**
- `crates/shadcn/bench.sh`, all 30 pages, before and after, on a quiet machine (1-minute load below the CPU count):
  - steady-frame allocations and instructions equal or better on every page;
  - bytes per frame equal or better.
  - It is expected to improve on pages with hidden content, since the H5 churn goes.
- Stress, as in CI:
  - `cargo run --release --locked -p shadcn --example stress -- --run --cycles=0 --monkey=0`;
  - the same with `--cold` and `GUI_COLD_CHECK=1`.
- New layout tests (in `layout/tests.rs`, counting with `Visits` and the allocation counter):
  - `a_hidden_subtree_marked_every_frame_costs_no_visit`: 100 hidden subtrees of 10 nodes, a bound signal written
    every frame. Resolved, walked and placed are 0, allocations are 0, and `wake_at` is `None`.
  - `revealing_a_retained_subtree_builds_nothing`: a 1,000-node subtree. No `Extra` is allocated, and visits are
    no more than marked plus changed-inherit nodes.
  - `toggling_hidden_siblings_is_linear`: 1,000 siblings, with counters checked at N and 2N.
  - `memory_does_not_grow_over_toggles`: 1,000 toggles; arena, `by_id` and ids stay constant.

## 6. Acceptance

Order of work: step 0 (§4), step 1 (seed triage), then red failure-class tests, then the peer shape. The
round ends when all of the following hold:

1. `seeded_structural_edits_keep_every_declared_nodes_id` is un-ignored and passes all 24 seeds × 40 steps.
2. A second run passes 200 seeds × 40 steps, the referee judging every committed frame. It can be `#[ignore]`d for
   CI time, but it is run and logged in `docs/m10/`.
3. `a_child_wrapped_in_a_layer_is_a_new_node_hidden_or_shown` is un-ignored and passes. So do the H1 to H4 probes.
4. **Broken variants still caught.** Each fault (a) to (e) of §3 makes the referee, or for (e) the repair test,
   fail; without the fault it passes. Revert proofs are logged in `docs/m10/k4e-r3-revert-*.log`.
5. **Failure-class tests**, each shown red before the code:
   - **Class 1:** a panic at the k-th resolve, for every k over a tree with hidden children, a hidden layer root, a
     nested layer and a dormant subtree. After the retry, `lost == 0` and referee A holds. Includes H1.
   - **Class 7:** hidden in a layer, a layer in hidden, hidden in hidden, and the two §4 tests.
   - **Class 8:** the repro, H2, a keyed reorder among hidden siblings, a component replaced while hidden (new ids
     on reveal), a kid removed and re-declared while its parent is hidden (new id), and a hidden text field beside a
     shown one with another handle.
   - **Class 10:** a node hidden by its own bound display comes back. So does one inside a dormant subtree once its
     ancestor is shown.
   - **Class 13:** the four cost tests of §5.
   - **Focus and flags:** a focused node hidden loses focus as a removed one does, and does not get it back on
     reveal. A hovered node hidden reads not-hovered after reveal.
6. `cargo test -p gui --lib` and `GUI_COLD_CHECK=1 cargo test -p gui --lib` are green. Known load-timing tests
   rerun alone if they fail under load. The listed suites from the r2 check are green: `fork_*`, `interaction`,
   `dumps`, `kept_closures`, `process_state`, primitives and shadcn.
7. `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` are clean.
8. The bench and stress checks of §5 are recorded in `docs/m10/`.
9. Verdict on popover, input-otp, sidebar, tabs and accordion. A change is a bug unless it is listed in
   `better.tsv`.
10. **Documents.** ADR-0026 "As built (K4e)" replaces the `Waiting`, `Hold` and adoption bullets with §1 to §3
    (retained offstage, held layers, homes and repair, ghost new ids). The "temporary bridge" bullet records that
    the bridge is gone.

**Bound.**
- One round. The architect expects no `Waiting`-like structure to come back.
- If the referee or review finds an identity hole after this shape lands, it comes back here as a design question,
  not as a round 4 patch.
- Ordinary findings go to the wave's open-issues document.

## 7. K8: what goes, what stays

**K8 removes (no callers left after run-once mount):**
- element reconciliation: `patch_children`, `stands_for` / `Evidence`, and the `ptr_eq` shortcuts;
- `Element::seg` as a match key;
- the eager structural patch of dormant content. A bound `display` flips the flag, and there is no element to
  reconcile.
- `Motion::splice` and the ghost's path mapping in `Motion::sample`. K4d's leaving lists replace them.
- `by_path` and `NodePath` in layout. Paths are derived only.
- the cold build's `carried_ids` by path. K8 decides how a cold mount names live ids, and revisits D039's cold
  paragraph then.

**K8 keeps (this is the run-once shape already):**
- retained offstage nodes, with the `offstage` flag and dormant marks: mark stops at offstage, `sum_below` takes
  only an offstage child's own RESOLVE, and dormant nodes are not sampled;
- held layers owned by the declaring (control) node;
- `new_id` as the only minting;
- the "no homeless node on unwind" invariant with `Homes` and `repair`;
- the frame-index validity rule;
- the referee and the generator.

## Alternatives considered

- **Patch `Waiting` again:** separate keys for layers and in-flow. Rejected by D039's revisit condition. The mirror
  is where every hole has been: each new exit from the tree has to be taught to it.
- **Hidden children in `children`, with the engine skipping `display: none`,** as taffy does. Rejected. Every
  layout algorithm (flex, grid, block, inline, stack, row), `count` and inline objects would have to filter, and
  that is risk spread across the engine for no guarantee that a sibling list does not already give.
- **Lazy hidden content:** build children only on first show, prune structurally while hidden. It keeps today's
  first-frame cost for `display: none` from the start. Rejected for now: it adds an "unbuilt" state and a second
  reconcile function for a workload of three components. **Revisit** if the bench shows a first-frame budget miss
  on those pages.
- **Retained leaving nodes matched by a ghost token, instead of new ghost ids.** This is K4d's leaving lists, done
  properly. Out of this round: the ghost is legacy and dies at K8.
- **Keep adoption for panics only.** Rejected: it keeps a path-keyed mirror. Repair keeps identity with no second
  structure, and it is checked by `lost == 0`.

## Revisit conditions

- A first-frame budget miss on pages with initially hidden content: consider the lazy alternative.
- An identity hole in held layers or repair found by the referee: return to the architect.
- `catch_unwind` at the root and layer sites showing up in the steady-frame instruction count: move to a drop guard
  with an owned slot.
