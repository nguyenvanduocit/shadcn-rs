# ADR-0046: Frame entries are addressed by stable slot

Status: accepted 2026-12-09, built by FRAME-SLOT (perf conditions D260, amended by D263 and D267; hit ordering
D268; see Amendments). Was proposed 2026-12-07 (architect, ENGINE-COMMIT design step for issues 176 and 249, split
to task FRAME-SLOT, D247). Consult performance-dx-lead before acceptance, because layout write, paint record
and compositor tables are hot paths. Absorbs the parked K5's "Inserted/Removed/Moved log". Amends ADR-0016's
frame-to-paint contract: changes are named by slot, not by index.

## Context

`Frame.nodes` is a dense `Vec<FrameNode>` in paint order (`crates/gui/src/layout/frame.rs:438-461`). Its index
is also the address that everything else uses:
- inside each node: `FrameNode.parent`, `clipper` and `layer`;
- in the frame: `Frame.behaviour`, `handles`, `FrameRefs` carriers and `Changed.index`;
- in paint: `Painter.placed` and the hit table;
- in compositor tables, and in every `usize` that interact and access hold.

When a node is inserted or removed, every later entry's index changes. So `rebuild_from(start)`
(`layout/write.rs:823`) splits the frame and every later node is placed again (`Write::Prefix`, `Write::All`).
Paint then sees `Since::Rebuilt` and runs `record_all` and `tables` over the whole frame
(`paint.rs:1052-1077`, `1710`).

Measured in issue 176 (`visits.placed`): one insert before N siblings costs 6, 66 and 1026 placements at
N = 4, 64 and 1024. Issue 249: one row appended to an `each` allocates 103, 117 and 125 times at 16, 256 and
1024 rows, and the walk is O(n). The rewrite also reaches every node after the change in paint order, which
includes all later layers.

This breaks "no per-row work in a long list" (class 13). It matters at the target scale because a list window
that shifts by one row is a structural edit at the window's edges. Each row crossing would then cost the
window plus the rest of the frame.

Owner: gui layout (frame write) with paint and compositor (readers). Workload: a 1M-row `virtual_each`
scrolled at display rate, with a page and two open layers after it in paint order. Also a 1024-row eager
`each` taking one insert at slot 0.

## Decision

1. **Address by slot.**
   - Each frame entry lives at a `Slot { index: u32, generation: u32 }` in a slab (`nodes`, with `behaviour`
     parallel), taken from a free list when its layout node first writes into the frame.
   - It is released when that node is released or leaves the frame (hidden, offstage, layer closed). The
     generation is bumped on reuse, so a stale slot never resolves to a replacement (the POPFIX rule for
     `NodeRef`).
   - The layout tree node owns its slot.
2. **Order by links, not position.**
   - Tree order is held in a separate hot table: `parent`, `first_child`, `last_child`, `prev` and `next`, as
     `Option<Slot>`. Layers are a list of root slots in stacking order.
   - An insert or remove touches the node, its parent and its two neighbours.
   - Paint order is a depth-first walk (`Frame::walk()`), which is the order the dense vector held.
   - Order comparison (`Frame::before(a, b)`, for Tab order and duplicate-`NodeRef` reports) walks to the
     common ancestor, O(depth).
   - Layer membership (today's `i < floor` tests) is read from the entry's layer root, which is stored per
     entry and rewritten only when a subtree moves between layers (RELOCATE).
3. **Changes are a slot log.**
   - `Frame.changes` records `Inserted(slot)`, `Removed(slot, parent)`, `Moved(slot)` (reparented or reordered)
     and `Changed(slot, before)`.
   - `Write::Prefix` and `rebuild_from` are deleted. `Write::All` stays only for a cold frame and a resize of
     the root.
   - A structural edit writes the inserted subtree plus O(1) link entries.
4. **Readers patch from the log.**
   - **Paint** keeps chunks keyed by slot. `record_changes` records an inserted subtree's chunks and splices
     them into chunk order through the same links, which is Chromium's cached-subsequence reuse by client id
     (`references/chromium/third_party/blink/renderer/platform/graphics/paint/paint_controller.cc:231, 339`).
     `record_all` runs only on a cold frame, a resend or a scale change.
   - **Hit, scroller and moving tables** are slot-keyed and patched per entry. The compositor's hit query keeps
     topmost-first order through the links it is sent. Its query cost must not get worse than today's.
   - **Access** already re-sends new nodes and parents whose child list changed, and now reads them from the
     log.
   - **FrameRefs** carriers and `handles` hold slots.
   - The window-key list (design note §2) holds slots.
5. **Budget, measured deterministically.** A structural insert of a k-node subtree into a container with N
   siblings, anywhere in the frame, costs:
   - `visits.placed` = k + O(1), independent of N and of what follows in paint order;
   - record, tables and compositor-index allocations independent of N.

   The issue 176 and 249 repros, extended to N = 4, 64, 1024 and 4096, pin this as a `FRAME-MEASURE` harness in
   `tools/measures.txt`. A window shift of `virtual_each` by one row costs O(row size).

## Peers

- **Chromium.** The layout tree is pointer-linked, and paint artifacts are matched by `DisplayItemClient` id,
  never by index. A structural change re-records only the changed subtree and copies cached subsequences
  (`paint_controller.cc:231, 339`).
- **Flutter.** `RenderObject` children are linked lists (`ContainerRenderObjectMixin`). Retained layers are
  re-added by handle (`references/flutter/packages/flutter/lib/src/rendering/layer.dart:708`).
- **Masonry and xilem.** Widgets live in an arena addressed by `WidgetId`, with per-widget child lists.
- **GPUI** (`references/zed/crates/gpui/src/window.rs:3883`) rebuilds a dense frame every frame. A dense index is
  sound there because nothing is incremental. That is the model our frame inherited and outgrew.

In every incremental peer, an entry's address is stable and order is derived from the structure. Where they
fall short: Blink re-walks a marked container's children for overflow (`scrollable_overflow_calculator.cc:28-80`,
noted in ADR-0042). Our links let the log name exactly the touched siblings.

## Alternatives

- **Order-maintenance labels (Dietz–Sleator) or a `SumTree` order index** (`crates/gui/src/sum_tree.rs`) on top
  of slots. These give O(log n) position queries and order comparison without a walk. No reader needs the nth
  node once the log names slots, and comparisons are rare (Tab, fault reports). Not adopted. Revisit if a
  profiled reader needs many order comparisons per frame.
- **Keep the dense vector, memmove the suffix and fix indices up.** Parent, clipper and layer indices still
  change in every later entry, and so does every external `usize`, so this stays O(trailing frame). Rejected.
- **Address by `NodeId` through a hash map.** This is stable, but it costs a hash on every lookup in the hottest
  loops (hit test, paint), and frees nothing that a slot does not. Rejected. Slots are dense `u32`s and
  `NodeId` stays the identity.

## Landing

- ENGINE-COMMIT (73, 83, 188, 249 allocations) lands first. Its scratch must be keyed by `NodeId`, or by
  position within one record pass.
- FRAME-SLOT follows, because both edit `paint.rs`, `compositor/` and `layout/write.rs`. About 313 sites in gui
  read `frame.nodes` or `frame.behaviour(i)`. They move to `Slot` in one pass, with no shim (no backward
  compatibility). `crates/shadcn/tests/inline_combobox.rs` is the only use outside gui.
- **First step (decision-critical check):** measure `visits.placed` and record allocations for a one-row
  `virtual_each` window shift with a page and a layer after the list. If the window shift already avoids the
  rebuild, the cost is limited to eager containers. The ADR still holds then, but the evidence goes in the task
  note.

## Verification

- **Structure generator:** gains insert, remove and move at random depths across layers. Its referee compares
  the walked frame (order, boxes, behaviour) and the painted scene against a cold rebuild at every step.
- **Broken variants the referee must catch:** a stale slot reused without a generation bump, and a missing
  `prev` link update.
- **Failure classes:** class 13 (the budget above), disposal mid-flight (a slot released while a hit target
  holds it must resolve to none), and re-entry (a hook that inserts during the log drain).

## Revisit when

- A reader needs position queries per frame (see Alternatives).
- Field data shows frames over about 100k nodes. The walk would then be costly for cold readers, and a summary
  tree should be considered.

## Files

`crates/gui/src/layout/frame.rs`, `layout/write.rs`, `layout/place.rs`, `layout/patch.rs`,
`layout/changes.rs`, `paint.rs`, `compositor/mod.rs`, `interact.rs`, `access.rs`, `layer.rs`, `focus.rs`,
`devtools.rs`, `inspect.rs`, `app.rs`, and `crates/shadcn/tests/inline_combobox.rs`.

## Amendments (2026-12-09, FRAME-SLOT)

- **Hit table (D268).** The hit table is not patched per entry. It is slot-identified and rebuilt in walk order at
  publication, in the same single walk that orders chunks, focus and the layer stack. Its array index is the paint
  sequence number, and each `Hit` names its target by `NodeKey` plus a generation-checked `Slot`. A structural insert
  costs N + 2 walk visits, gated as an EXACT key; a steady frame does 0 walks. Moving to O(changed) tables needs a new
  ADR, triggered by more than about 100k hit boxes in field or RELEASE data, or by this pass becoming the main
  per-edit cost after LIST-COORDS.
- **`Frame::before()` cost.** It costs O(depth + sibling distance) and is used only for diagnostics, such as
  duplicate-`NodeRef` reports. Tab uses one ordered walk, and no hot path calls `before()`.
- **Window shift (D263, D267).** Slots cannot remove the per-row geometry writes of a one-row virtual window shift,
  because `virtual_each` compacts its column. That budget moved to LIST-COORDS
  (`docs/m10/design-2026-12-09-list-coords.md`, D266).
- **Public API.** `Frame.nodes` and `FrameNode::layer` are removed. The readers are `Frame::walk()` and
  `Frame::layer_of(i)`.
