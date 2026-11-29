# K4e r3: the two identity holes (architect ruling, D043 return)

Inputs:
- `docs/m10/k4e-codex-hunt-r3.md`, both repros.
- The end of `docs/m10/k4e-progress.txt` (r3).
- `docs/m10/arch-k4e-peer-shape.md` (D043).
- Code: `layout/patch.rs` (`renew` :105, `corresponds`/`fits` :61-73, `hold_layers` :378, `walk` :515,
  `patch_children` :1052), `layout/write.rs` (root :110-140, layer loop :225-330), `layout/mod.rs`
  (`root_path` :906, `Faults` :815), `layout/identity.rs` (`Evidence`), `layout/referee.rs`,
  `layout/referee/tests.rs` (`edit_some` :122), `motion.rs` (`hidden` :1041, `left` :1068).

## Verdict on the shape

D043 says a hole found after the shape lands comes back to the architect as a design question. Both
holes are places where the code departs from rules D043 already states. Neither shows that the shape
is wrong:
- **Hole 1** breaks D043 §1: "structure under them reconciled on element change". The rule was built
  for offstage children but not for the held layers of an unplaced declarer.
- **Hole 2** breaks D043's invariant, where the window-root slot is one of the four homes, each
  matching "by segment and `stands_for`". The root slot (and `renew` in general) matches by
  `stands_for` alone.

The referee was right in both cases. Its chain includes the root key, and `observe` sees removals
under hidden content. The generator never made either edit:
- it never touches the root;
- its inserts always mint fresh keys, so a removed key is never declared again, which is exactly what
  check C needs to fire.

So the shape stands. The fixes are local, each to one predicate or one function.

## 1. Root-cause rules and where each lives

### Rule 1: a held layer the declarer keeps is queued or reconciled, never neither

Cause:
- `hold_layers` matches held layers to `Deferred` kids by segment and root evidence.
- The layer's content is patched only when the layer loop places it (`write.rs` `renew` at :262).
- An unplaced declarer queues nothing: it is offstage itself, under a quiet (hidden or dormant)
  ancestor, or a node in an unplaced layer.
- So its held layer's subtree is never reconciled to the new element. On reveal, the retained subtree
  is patched from the latest element, and the old keyed child (`n2.1`) still matches.

**Rule.** Within one call of `LayoutTree::hold_layers` (`patch.rs:378`), every held layer that keeps
a node either:
- **(a) is declared**, pushed as a `LayerTodo` and so renewed by the layer loop this pass, when the
  declarer will be placed; or
- **(b) is renewed in place, quiet**, when it will not be placed. This is the same `renew` with
  `quiet`/`hid` set, the path `t.path` would have had, and the inherit an unplaced owner gives
  (`invisible: true`, plus the declarer's `dormant` and `inert`).

There is no third outcome.

The home of the rule is `hold_layers`:
- It takes one extra input, `placed: bool`. This is the same condition that today decides whether
  `declare` is called: `!quiet && !r.hidden` for the declarer.
- The `declare` calls move into `hold_layers`, so a single loop decides queue-or-renew per layer. The
  callers (`patch_children` both paths, `walk`, and `patch`'s no-kids branch) stop calling `declare`
  themselves.
- The point is that "is this layer handled this pass" cannot be split across two functions again.

Details that follow from the rule:
- **The `ptr_eq` short cut applies.** D043 §1's dormant early return also covers a held layer whose
  root was last patched from the same `d.child`. A clean hidden declarer therefore costs nothing per
  frame.
- **No new nodes.** A held layer with `node: None` that is declared while unplaced stays unbuilt.
  Building it on reveal gives it a new id, which is what it would get anyway, so identity is
  unaffected and the cost moves to first show.
- **Drop the memo.** If a quiet renew changes anything (structure or `Change != None`), it sets
  `memo = None`. Otherwise reveal could reuse a placement computed for the old content (`write.rs`,
  `reuse` filter).
- **Nesting comes free.** Declarers inside a quietly renewed layer's content reach `hold_layers` with
  `placed = false`, so nesting needs no extra code.
- **Peers.** Vue patches Teleport content as children of the Teleport vnode whether the target is
  mounted or not (`runtime-core/src/components/Teleport.ts:204-222`). Flutter's `_OverlayPortalElement`
  updates its overlay child as its own child whether or not the portal is showing
  (`widgets/overlay.dart:2422-2445`). Reconciling with the declarer and placing with the layer loop
  are separate steps in both peers. We keep them separate because a layer's inherit comes from the
  placed frame (`shown_at`).

### Rule 2: every home matches by segment and evidence, through one predicate

Cause:
- `renew` (`patch.rs:115`) decides `same` with `corresponds`, which is `Evidence` (kind and instance)
  only.
- `patch_children` and `hold_layers` add the segment themselves, but the window root does not.
- The root's path is the constant `[Index(0)]` (`mod.rs:906`), so its key is in neither the path nor
  the match.

**Rule.** A retained node stands for an element at its home iff its own segment and its `Evidence`
both equal the element's. The single predicate is `LayoutTree::fits` (`patch.rs:70`):
- `renew` uses `fits(n, el, path.last())` instead of `corresponds`.
- `hold_layers`' two inline copies call `fits`.
- `patch_children`'s index lookup ends in `fits`.
- `corresponds` stays a private helper of `fits`, with fault (a) still attached there.

Root path:
- The window root's path is derived from its element each pass, `NodePath([root.seg(0)])`, in
  `write.rs` where the root is renewed.
- The stored `root_path` constant goes.
- So a key change gives a new path, `fits` fails, and the old root and its subtree are released.
  Cold `carried_ids` by path is then right with no change.
- This matches the referee's chain, which starts at `seg_of(root, 0)`.

## 2. Referee and generator

### Check D: no frame node goes unjudged

Today `check` skips every frame node that `below` cannot pair with a declaration (`referee.rs:293`,
`let Some(..) = mine else { continue }`). It only counts them in `unpaired`. Any node with a wrong
segment, and the whole subtree below it, is therefore invisible to A, B and C.

Ghosts are spliced into the element tree that `check` receives, so they pair like any other
declaration. A correct tree has no legitimate unpaired node.

Required:
- Every frame node pairs with exactly one declaration. `unpaired != 0` fails with the node, its frame
  path and its `FrameNode.seg`.
- If the engineer finds a legitimate unpaired class while making this change, it gets a named,
  counted exemption in `referee.rs` and a line in this file. It does not get a silent `continue`.

### Broken variants

Three new faults in `Faults` (`mod.rs:815`). With each on, the named check fails; with it off, it
passes. Revert proofs go in `docs/m10/k4e-r4-revert-{f,g,h}.log`.
- **(f) `root_ignores_segment`.** `renew` uses `corresponds`, not `fits`, which is hole 2.
  Caught by B in the generator and by `changed_window_root_key`.
- **(g) `unplaced_layers_wait`.** `hold_layers` with `placed = false` neither queues nor renews,
  which is hole 1. Caught by C in the generator and by `replaced_child_of_unplaced_layer`.
- **(h) `misplaced_segment`.** One node's `FrameNode.seg` is written as `Index(0)`, for example the
  first keyed non-root node of a frame. Caught by D. Without D the test passes, and the log shows
  that.

### Generator edits

`referee/tests.rs`, `edit_some`:
- **Root edits.**
  - The root is in `places` for a key change: a new key, or back to a key it had before.
  - The root is in `places` for a hidden toggle, so the frame is empty while it is hidden.
- **Re-declaration.** `remove` pushes the removed `M` into a pool. A new `redeclare` edit inserts a
  pooled `M` with its original keys and `n`s, at its old parent or another one, so C is exercised.
- **Layer content under an unplaced declarer.** A composite edit picks a declarer with `layer` kids,
  hides it (or an ancestor), removes a keyed kid of the layer content, and puts it back with
  `redeclare` within the next few steps.

Acceptance:
- With faults (f) and (g) each on, the 24-seed run fails on at least one seed. The failing seeds are
  logged.
- With no fault, 24 seeds and 200 seeds pass, logged as in r3.
- Both Codex repros become named tests in `layout/tests/peer.rs`, red on HEAD.

## 3. Motion while hidden, and allocation on hide and reveal

**Hiding stops animations: YES. This supersedes D043 §1's "motion state kept, sampled by the frame
clock on reveal".**
- **Spec.** CSS Animations 1 §3 says `display: none` ends running animations and showing again
  restarts them. CSS Transitions 1 cancels a transition on an element that stops being rendered.
- **Reference.** The reference (shadcn-vue in Chrome) behaves this way. The `caret_blink` test showed
  that the content-visibility rule I chose diverges from what users of input-otp see.
- **Simplicity.** Nothing is kept to catch up on, and hidden nodes are never sampled.
- **Scope.** `Motion::hidden` stays as built. It must not start an exit. Its effect is limited to
  nodes going offstage, and `Presence::Kept` content follows it.

**Allocation: accept 12–13 for hide and reveal, as resolve cost, not move cost.**
- D043 §5's "hiding allocates nothing" was about moving nodes between homes. `rehome` achieves that
  with spare lists.
- The 12–13 are the root's own binding re-resolve, which a shown style change pays too. Hide and
  reveal are discrete events, not steady frames, so the B0 steady-frame zero budget is not touched.
- Condition: a test shows the count is independent of subtree size. Hide and reveal at 10 and 1,000
  nodes, without motion, allocate the same.
- Performance-dx-lead owns the number. The EM routes it there for confirmation, and an O(n) result
  reopens the question.

## 4. Exits of nodes removed while hidden: skip now

A node removed while offstage, or under an offstage ancestor, has no pixels for an exit to show.
Today it keeps `exit` through `Motion::hidden` (`motion.rs:1041`, "its exit as last laid out
stays"), so `Motion::left` starts a leave (:1075). The effects:
- frames run for invisible content, which breaks D043 §5 ("a hidden spinner schedules no frame");
- the ghost is spliced back into a hidden parent for the exit's length.

That is a D043 invariant in K4e's own module, so it is in scope.

**Rule.** The exit belongs to a laid-out node. `Motion::hidden` drops `exit` along with transitions
and animations.
- Reveal marks moved descendants `RESOLVE` (r3) and resamples them, which sets `exit` again.
- So the rule lives in one place, `Motion::hidden`, with no check at release.
- The stage report still says `Exiting` and then forgets the node, through the existing no-exit arm.

Tests:
- A node with an exit removed while hidden: no frame is scheduled, no ghost appears, and its id is
  freed in that pass.
- The same node revealed and then removed plays its exit.

K4d: its leaving lists (D041) must follow the same rule, so a row whose node is offstage leaves at
once. This goes to the EM as a note for K4d, not as a K4e edit in K4d's paths.

## 5. Recommendation to the engineering manager

**One more round, K4e r4 (cap 3 to 4, within base+2), for exactly these items:**
1. Rule 1: `hold_layers` queues or quiet-renews, takes over the `declare` calls, and drops the memo on
   change.
2. Rule 2: `fits` in `renew` and in every home, and the root path derived from the root's segment.
3. Referee check D, faults (f), (g) and (h) with revert logs, and the generator edits of §2.
4. `Motion::hidden` drops `exit`, with the two §4 tests.
5. The size-independence allocation test of §3.

Each item gets a red test first. The acceptance items of D043 §6 that concern identity (1 to 7) are
re-run, logged under `docs/m10/k4e-r4-*`.

**Out of r4 (open issues, owners as filed):**
- The dashboard `click @0` stress failure. The script clicks the dialog label (`scenes.rs:295`); it
  fails with K4e's changes disabled.
- The bigtable and feed "made with no scope" panics, which are K4d's.
- The tree-wide +7 allocs, attributed under D044 §7.
- The Opus nit at `patch.rs:1161`, where `homes.old` is indexed by declared index: structure is set
  too often, the result is correct, and it goes to the open-issues doc.

**Bound.**
- If r4's referee, now with D, (f), (g), (h) and the new edits, finds another identity hole, it is
  not patched.
- A third hole would mean that splitting reconciliation (declarer) from placement (layer loop) is the
  wrong cut. The design question then is whether layer content is always reconciled at declaration,
  which needs inherit decoupled from the placed frame.

## Revisit conditions

- A hole in held layers after r4: the cut described above.
- A hide or reveal allocation count that grows with subtree size: the cause is a per-node step in
  `leave_frame` or reveal marking, and moving work there is reconsidered.
- A reference page where a hidden-then-shown transition visibly differs from Chrome: re-check §3
  against CSS Transitions' before-change style rule.
