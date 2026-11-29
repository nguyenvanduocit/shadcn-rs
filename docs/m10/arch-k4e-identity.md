# K4e node identity: architect ruling (design step before review r3)

Requested under review SKILL §3 ("a repeated failure class goes to design, not to round 3").
Inputs: /tmp/m10/k4e-fix-r2.md, /tmp/m10/k4e-progress.txt (--- r2 ---), k4e-codex-r1/r2.md,
k4e-codexh-r2.md, ADR-0026 "As built (K4e)", layout/identity.rs, patch.rs, write.rs, mod.rs, element.rs.

## Verdict: (b) one bounded change first, then review r3

The r2 identity rule stays as it is. One verification change goes in before r3: a cross-frame
identity referee. The cold build also stops adopting live records. Nothing else changes in the rule
or in the parking mechanism.

## 1. Is r2 the prior-art rule? Does it close class 8 by construction?

### What the peers do

**Flutter.**
- An element is the identity. `Widget.canUpdate` = same runtimeType and same key
  (references/flutter/packages/flutter/lib/src/widgets/framework.dart:384).
- `Element.updateChild` / `updateChildren` (framework.dart:4017, :4160) match new widgets only
  against *this parent's* old child elements.
- A deactivated child (`deactivateChild`, :4667) goes to `_inactiveElements` (:2123). Only an
  explicit GlobalKey can take it back (`_retakeInactiveElement`, :4516, which checks `canUpdate`
  again). Anything else is unmounted at `finalizeTree` (:3374-3379).
- No path-based adoption exists. A replaced parent's old children are unreachable because they
  were only ever reachable through that parent's element.
- Hidden is not unmounted. `Offstage` (widgets/basic.dart:3637) keeps the element and its state
  and only skips paint and hit testing (rendering/proxy_box.dart:3771).
- An overlay child is an element *of the declaring element*. `_OverlayPortalElement` holds
  `_overlayChild` and reconciles it with `updateChild` inside its own `mount` and `update`
  (widgets/overlay.dart:2422-2445); only its render object lives in the Overlay.
- A build error replaces that element's output with an ErrorWidget (framework.dart:5860). The
  ancestors' elements persist.

**Vue.**
- `isSameVNodeType` = same type and same key (references/vuejs/packages/runtime-core/src/vnode.ts:380-392).
- The vnode tree is the identity. `v-show` only sets `display` (runtime-dom/src/directives/vShow.ts:3-9).
- A Teleport's content is patched as a child of the Teleport vnode in its declaring parent,
  `n2.el = n1.el` (runtime-core/src/components/Teleport.ts:204-222). Only the host nodes move.
- Teleport bugs are about mount timing and target switching, never about content identity, e.g.
  #14876 (Teleport.spec.ts:292) and #7835 (:1106).

**The rule all of them share.** Identity is a property of a retained node. Matching happens only
among one retained parent's old children, by kind and key. A portal's or overlay's content is a
child of its declaring node. Hidden content stays in the tree. Reuse across parents needs an
explicit global key.

### What r2 is

**The visible path is already that rule.** `patch_children` (patch.rs:953-1117) matches by
(seg, kind) and `stands_for`, among `node.children` only.

**r2 is not that rule.** Three exits take nodes out of the retained tree while their identity must
survive:
- display:none (`hide`, patch.rs:347-403);
- a layer not visited this pass (write.rs:369-381);
- a panicking pass (`forget`, write.rs:55-95).

r2 then rebuilds correspondence from a second structure, `Waiting` (identity.rs:105-211). It is
keyed by path, records the parent id, has three hold kinds and walks holder chains (`waits_on`,
:338-379). In effect, `Waiting` is a hand-maintained mirror of the subtree the tree dropped.

**Within that mirror, r2 does apply the peer rule at one point.** `take_id` (identity.rs:218-251)
requires (a) the same `Evidence` and (b) `rec.parent == parent`. Rule (b) is the "only among this
parent's children" clause. Because every record carries its parent id and nothing is ever built
under a released id, a replaced parent's descendants cannot inherit. So for the replacement class
(r2 findings 1 and 2), class 8 is closed by construction, given two assumptions:
- every waiting record is written with its true parent id;
- adoption is top-down, so a parent takes its id before its children ask.

**It is still per-site in one sense.** Every new way a node can leave the tree has to be taught to
`Waiting`: hidden, hidden-under-hidden, layer under hidden, panic, motion. Rounds 1 and 2 were
spent finding exactly those exits. The mirror, not the rule, is where the defects live. The
prior-art shape removes the mirror: hidden nodes and declared layers stay in the retained tree as
children of their parent or declaring node.

### Why the mirror is not replaced now

K8 replaces `patch`/`patch_children` with `mount`. Under run-once, a hidden node is a mounted node
with a bound `display`, and a layer is mounted by its declaring control node. Both give the peer
shape with no adoption at all. A pre-K8 restructure of the legacy patch would be thrown away at K8.

So `Waiting` is ruled a **temporary bridge with a removal milestone of K8**. ADR-0026 "As built
(K4e)" must say so, and the K8 check is: `Waiting` and path adoption deleted, with no callers left.

### Holes for r3 to probe (PLAUSIBLE until a PoC exists)

- **H1: panic between take and insert.**
  - `take_id` removes a record from `Waiting` (identity.rs:238-242) before the node exists in
    `by_id`.
  - If `build` then panics (a style or display closure on a node being re-taken), the record is in
    neither place.
  - `forget`'s `records()` (identity.rs:384) cannot see it, so the retry mints a fresh id.
  - Class 1 + 8. Probe: a node under a hidden ancestor whose display binding panics on reveal.
- **H2: a keyed layer whose content key equals an ordinary sibling's key.**
  - The layer is placed as its content (element.rs:926-927), so both have the same path.
  - The layer's `declared_by` is found through `by_path.get(&t.anchor)` (write.rs:289) and layer
    lookup is by path (write.rs:263), so the path may alias.
  - Class 7 + 8. A duplicate key is user error, but the ids must still be injective and never swap.
- **H3: nested layer under a hidden layer root.**
  - A layer declared inside layer L, where L's root is hidden.
  - `waits_on` follows `parent` = `declared_by` into a node that is itself a waiting layer root.
  - Probe: reveal order outer then inner, and inner then outer.
- **H4: an exit ghost whose parent is then hidden, and the reverse.**
  - These are the two holds `Motion` and `Hidden` meeting in one `waits_on` chain (identity.rs:367-373).
- **H5: hidden churn (performance, not identity; for performance-dx-lead).**
  - Any parent with a hidden child fails the `same` fast path (patch.rs:968-978). Hidden kids are
    not in `node.children`, so the counts differ.
  - On every children patch it rebuilds each hidden kid: `build` → `take_id` → `Extra` alloc →
    `hide` → `release_as`.
  - Cost is O(hidden kids) allocations per parent re-patch, e.g. tabs with hidden panels.
  - This predates K4e, and the bench did not move. It is recorded as an issue, not a K4e blocker.
  - Removing it is a second reason to keep hidden nodes in the tree. That happens by construction
    at K8.

### Revisit condition

If the r3 referee or review finds **one more** class-8 or class-7 identity hole that lives in
`Waiting` (a missing exit or a wrong hold), K4e stops patching `Waiting`. It switches to the peer
shape now: display:none children stay as retained nodes in `node.children`, flagged and skipped by
layout, paint, hit testing and a11y, and declared layers are held by their declaring node's
`Extra`. The engineering manager does not schedule a third round of `Waiting` fixes.

## 2. Class 11: the independent referee

A single-frame cold check **cannot** referee identity.
- Identity is a cross-frame property: an id names the same declared node in frame t and frame t+1.
- A wrong rule that swaps or inherits ids produces frames that are each self-consistent.
- Cold seeded from live records (mod.rs:1272-1276, `waiting.adopt(w.correspondence())`) repeats the
  live rule.
- `carried_where_built` (mod.rs:1294-1308) only checks within a frame, by `Element::seg`. That is
  the function that held finding 2's bug.

**Ruling.** Identity is refereed across frames by a declared-key referee. The cold check is a value
referee and stops running the adoption rule.

### Referee (owner: `testing.rs` / `Scenario`; on under `GUI_COLD_CHECK=1`)

**Chain.** For every element in the frame's element tree (the input, including display:none
subtrees and `Deferred` content), the referee computes a *declared chain*: the list, root to node,
of the referee's own segment.
- The segment is `component_key` + instance `OwnerId`, else `key`, else static `place`, else index
  among siblings, plus the element kind.
- A `Deferred` is transparent: its content takes the segment, and the chain continues through the
  declaring element. This is the portal rule.
- The segment is computed in `testing.rs`. It does **not** call `Element::seg`, `take_id`,
  `stands_for`, `Evidence`, `Record`, `Waiting`, `by_id`, `records()` or `correspondence()`.

**Pairing.** Each `FrameNode` is paired with the element it was laid out from, within that one
frame. Pairing may use the frame's parent links and the element tree's structure: it only has to be
right inside one frame. The identity judgement uses only the referee's chains and its own
cross-frame maps.

**State.** The referee keeps two maps across frames:
- `last: chain -> NodeId`;
- `ever: NodeId -> chain`.

**Assertions after each committed frame:**
- **A, kept.** A chain declared in every element tree since it was last shown has the same id when
  shown.
  - This covers hidden and reshown nodes, partial reveal, layers under a hidden anchor, and panic
    retry.
  - A panicked pass does not undeclare anything.
- **B, never renamed.** An id is never shown for a chain other than `ever[id]`.
  - This covers swaps, replacement inheritance and keyed layer reorder.
  - Exit ghosts (frame nodes with no declaring element) are exempt from pairing but not from B.
- **C, removed is new.** A chain that left the element tree and is declared again gets an id not
  in `ever`.
  - Generation bump: the same slot is allowed, but the id differs.

**Broken variants it must catch.** Each must make the referee fail, and each is shown as a revert
proof:
- the existing test faults `skip_correspondence` (rule a) and `skip_parent` (rule b);
- a fault that reverts `Element::seg`'s `Deferred` delegation to `Index` (finding 2);
- a fault that frees hidden ids instead of parking them (rule A).

**Closing the class.** A seeded generator over `testing::RandomTree` with structural edits runs
through the referee for N seeds (`run_seeded`). The edits are:
- toggle display at a random depth;
- reverse keyed siblings;
- replace a component instance at its key;
- wrap a child in `deferred`;
- a panicking binding for one pass.

This is what ends review whack-a-mole: reviewers add edit kinds and do not hand-write repros.

### Cold check change

- The detached tree no longer gets `waiting.adopt(w.correspondence())`.
- A detached tree's node takes the id the *live frame* shows at the same derived path when the kind
  matches. Otherwise it gets a cold id. The live frame is the real output; no records are read.
  Hidden nodes are not in either frame, so nothing is lost.
- `correspondence()` and adoption on the cold path are deleted.
- ADR-0026's sentence that the cold check catches faults (a) and (b) becomes: "the identity referee
  catches them".

## Decision record

Recorded as an architect decision in area `architecture`. See `docs/decisions.tsv`.
