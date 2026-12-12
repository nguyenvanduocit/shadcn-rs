# ADR-0054: A list publishes what it laid out, and calls no owner

**Status.** Proposed 2026-12-12 by the architect, for issue #1089 (the remainder of #922) and the STEADY-LIST-HOOK
r1 Codex finding (stale anchor).

Decisions:
- D411: outputs instead of hooks;
- D412: `Stick`;
- D413: a request retires into a derived anchor;
- D414: the dirty worklist;
- D415: #33 and #35.

The ADR is not accepted. Acceptance needs three things:
- the performance-dx-lead's budget call (issue #1096);
- LIST-OUTPUTS landing with its referee and broken variants;
- failure class 57 added to `docs/failure-classes.md` (issue #1095).

**Relations.**
- Amends ADR-0014, "Virtual list" and L10: the list no longer runs an owner hook after layout.
- Completes ADR-0026's lifecycle rule, "`on_updated` has no heir; a part watches what changed and asks for
  `after_layout`", for lists and scroll containers.
- Removes `Site::ListLayout` and `Site::ScrollLayout` from ADR-0036's gate. Owners become effects, which the gate
  already covers, together with ADR-0028 rule 5 and the frozen rules.
- Keeps ADR-0032's ordering of scroll by what the UI has seen.

Research note, with every peer citation: [research-2026-12-12-steady-list-root](../research-2026-12-12-steady-list-root.md).

## 1. Context

AGENTS.md says there is no redraw in a steady frame and no per-row work in a long list. Even so, message-scroller at
rest spends 86,701 instructions per steady frame in its owner callback, out of 270,342.

`ListState::on_layout` and `ScrollHandle::on_layout` are persistent hooks. The frame calls them on every pass, for
every tracked handle:
- `after_layout` iterates `frame.handles`, `crates/gui/src/app.rs:2129-2150`;
- the call happens from `lay_out_once`, `app.rs:1108-1160`.

A hook may read state the engine cannot observe: a captured `Cell`, `get_untracked`, or message-scroller's metadata
closure (`crates/shadcn/src/message_scroller.rs:1033-1037, 543`). Skipping such a hook is therefore unsound. Four
tasks in a row tried to certify its inputs with skip checks (STEADY-INSTR, SCROLL-COST, issue 909,
STEADY-LIST-HOOK), and each review found another input it had missed.

The shadcn React original is change-driven. It uses `onScroll`, `ResizeObserver`, `MutationObserver`, and an
`IntersectionObserver` that is created only when something subscribes to it. The port folded all four into one
per-layout callback.

## 2. Decision

### 2.1 Outputs, not hooks (D411)

`ListState` publishes the following tracked outputs:

```text
view()        -> ListView { width, viewport, top: f64, extent: f64, end_space: f64 }
rows()        -> Rc<[RowLayout]>        // laid out, pins included, data order
stick()       -> Stick
wheels()      -> u64                    // the reader's scroll gestures
focused_row() -> Option<u64>            // now tracked
derive(f: Fn(&ListView, &[RowLayout]) -> T) -> Computed<T>
```

**`ListView` carries facts, not derived ranges** (D427, issue #1107):
- `extent` is the rows only, measured and estimated.
- `end_space` is the room below the last row that the settled pass applied. It is a resolved value, whether manual,
  natural, or computed by a `Stick`.
- Every range is derived from these fields. The scrollable range is `extent + end_space - viewport`. Message-scroller's
  `end` flag reads `extent` without the end space. No derived duplicate is published.
- `ListState::end_space()` reads the published value, so there is one source.
- A virtual list's `ScrollHandle` range is not used for this. It is window-local in the relocatable band, so a clamp
  read from it is wrong at scale (class 34).

Rules for publishing and reacting:
- The list's engine step writes each output only when the new value differs from the old one, by structural
  `PartialEq`. An equal value wakes no one.
- `derive` is lazy, so an output that nobody reads costs nothing.
- Owners react with `watch` or `Effect`.
- The runtime flushes effects at the write, so an effect runs inside the hook step and under the gate. If it writes
  anything, the step returns `true` and the frame lays out again under `LAYOUT_PASSES`. Feedback therefore shows in
  the same frame, as it does today.
- A loop that reaches the pass cap reports the sites of the effects that wrote during the cycle.

`ListState::on_layout` and `ScrollHandle::on_layout` are deleted. `ScrollHandle::layout()`, which is already tracked,
is the only way to read a scroller's geometry. The one-shot `component::after_layout(f)` remains as the escape hatch.

### 2.2 Scroll policy is the engine's (D412)

```text
enum Stick {
  Free,
  End,
  Row { row, key, edge: Start|Center|End, margin, hold: UntilPlaced|WhileGrowing, then_end: bool },
}
```

The list resolves `Stick` in its own step, on passes where its geometry or its `Stick` changed. That step does four
things:
1. It holds the room required by the placement, `target + viewport - extent`, while that difference is nonnegative.
   Zero is an exact fit. A negative difference means the content has outgrown the room.
2. It computes the anchor.
3. It releases `UntilPlaced` once the row is measured and shown where it was asked.
4. It turns `WhileGrowing` into `End` when `then_end` is set and the row outgrows the room below it.

Transitions:
- A wheel, drag or keyboard scroll by the reader releases the current hold to `Free`. The presented
  anchor keeps the room needed to support it. Moving up or adding data consumes that room.
- Returning to the end while following is enabled sets `End` again. During migration, explicit
  `set_end_space` padding counts toward this end. Temporary room supporting an anchor does not.
- A programmatic one-shot replaces the current placement and preserves permission to follow.
  This applies equally to jumps, centred requests and `Row { hold: UntilPlaced, .. }`. Reaching the
  end after a one-shot therefore resumes a previously enabled follow.
- A standing policy sets the permission. `End` enables it, `WhileGrowing` uses `then_end`, and
  `set_stick(Free)` or `follow_tail(false)` disables it.

`ScrollHandle::follow_end(bool)` gives the same release and re-arm rules to scrollers that are not virtual lists.

### 2.3 A request retires into the anchor its placement shows (D413)

The list's position is `Position::{Asked(Request), Held(Anchor)}`. A request leaves `Asked` only by becoming `Held`,
in the same write. The new anchor comes from the placement that the pass actually applied: the first laid-out row
whose bottom lies past the viewport top. The key comes from the built row, never from the request. `SettledLayout` is
built only from a `Held` position derived in that same pass.

Invariant, at the end of every settled pass: the position is `Held(anchor_of(presented offset))`, or it is `Asked`
and the target is not yet measured or placed. The invariant covers the clamped, centred, bottom, unpinned and aligned
branches.

### 2.4 Zero at rest by construction (D414)

`after_layout` runs over a dirty worklist of handles. A handle joins the worklist when one of these happens:
- `ScrollHandle::laid_out` changes its layout;
- a compositor scroll or the wheel adds to it;
- its reach changes;
- a list write or plan bumps its version;
- a `Stick` or a request is written.

A steady frame makes 0 handle visits, runs 0 list steps and runs 0 owners. The `SettledLayout` stamp cache is deleted.
A debug "visit all" referee may keep it.

This lands only after `on_layout` is removed. Until then an opaque owner still exists, and the skip would be unsound.

### 2.5 Message-scroller, expressed in these terms

- The data effect issues commands when the data changes:
  - an anchored turn appended → `Row { Start, margin + peek, WhileGrowing, then_end: auto_scroll }`;
  - a prepend → nothing, because the key anchor holds;
  - the first data → the default position.
- `scrollable` and `visibility` are `derive` values.
  - Visibility reads metadata through tracked `items`.
  - It keeps a sorted anchor index that the data effect maintains incrementally.
- `autoscrolling` is a `watch` on `view().top` while `stick() != Free`, plus the existing timer.
- `place`, `set_end_space`, `hold_settle` and `sync_follow` are deleted.

## 3. Alternatives

1. **Keep the hook and certify its inputs** (the stamp cache, then more compared inputs). Rejected. Opaque reads make
   the certificate unsound by construction (proposed failure class 57), and every round found another input.
2. **Event-only handler, as in GPUI's `set_scroll_handler`.** Rejected. It misses visible-range changes that come
   from growth or data edits rather than from a scroll.
3. **Coarse `layoutInfo` with `neverEqualPolicy`, as in Compose.** Rejected. Every remeasure wakes every reader, and
   Compose's own documentation warns of recomposition loops. Equality and `derive` avoid both.
4. **Notify after the frame, as Flutter's `ScrollMetricsNotification` does.** Rejected. It leaves a one-frame lag that
   the anchor and end-space feedback cannot afford.

## 4. Peers

- **Compose `LazyListState`.** Exposes snapshot-state outputs, measures only when invalidated, and treats a request
  as a start position that the measure overwrites.
- **Flutter.** Applies offset corrections inside layout (`scrollOffsetCorrection`, `correctBy`) and sends
  notifications only on a change.
- **GPUI `list`.** Owns follow-tail as engine state. Its bug-named tests are carried as generator cases.
- **Chromium `ScrollAnchor`.** Queues anchoring only when layout touches the scroller, and clears the anchor on an
  explicit scroll.

Citations are in the research note, §2.

## 5. Verification

The seeded list generator judges both anchors and owner outputs independently of the engine's rule.

- **Anchor.** Derived from the frame tree (the presented offset, the bounds and keys of the laid-out rows) and the
  test's own height and key model. It never calls `layout_anchor`, `compute_at` or `ListLayout`.
- **Outputs.** Compared with the model after every step.
- **Owner runs.** Counted exactly: they must equal the number of steps in which the model's outputs changed.
- **Metadata-only edits.** Included in the steps.
- **Duplicate keys** (closes #35). The generator emits them, and focus and anchor are judged for determinism and
  cold equality.

Broken variants that must be caught:
- retiring a request without deriving the anchor;
- publishing without the equality check;
- reading metadata untracked;
- leaving wheel input out of the worklist;
- releasing `End` on a programmatic scroll.

Failure-class tests: 1, 2, 3, 9, 11, 13, 37 and the proposed 57. Measures: the `STEADY_LIST-MEASURE` fields
`owner_runs`, `handle_visits` and `list_steps` are 0 at rest, on message-scroller and on lists of 1,000 and 100,000
rows.

## 6. Budgets

Budgets are set by the performance-dx-lead (#1096).

Proposed:
- the zero-at-rest ratchets above;
- at most +5% in instructions on a scripted message-scroller scroll, and no rise in allocations per frame.

Expected steady cost on message-scroller is about 180K instructions, or about 130K once `focus::node_of` is fixed.
That is an estimate to be measured.

This ADR does not claim the message-scroller script p95 (18 ms budget) or the commit-allocation cap (24). Their
attribution is #1096, linked to issues 646 and 724.

## 7. Migration (one writer at a time, D340)

1. **STEADY-LIST-HOOK r2** (engine lane, within its cap): §2.3.
2. **LIST-OUTPUTS** (engine lane, cap 3, gpt-6.3-astra xhigh): §2.1, §2.2 and the generator. `on_layout` stays as a
   temporary boundary until task 4.
3. **LIST-OUTPUTS-PORT** (port lane, cap 2): message-scroller, primitives `select` and `scroll_area`.
4. **ON-LAYOUT-REMOVE** (port lane, cap 2): delete both hooks and the two gate sites. Move the 14 chatcn call sites,
   gui-pbt, and the gui tests that probe through `on_layout`. Workspace check: no `on_layout(` on `ListState` or
   `ScrollHandle`.
5. **HANDLE-WORKLIST** (engine lane, cap 3, gpt-6.3-astra xhigh): §2.4.
6. **performance-dx-lead**: bench and attribution (#1096).

## 8. Revisit if

- An owner need cannot be expressed with `derive`, `watch`, `Stick` and the one-shot `after_layout`.
- An anchored turn or follow lands one frame later than it does today.
- Effects on outputs reach the pass cap in ordinary use.
- Instructions on a scripted scroll rise by more than 5%.
- The worklist's dirty sources turn out not to be enumerable. The fallback in that case is to visit the handles whose
  container was laid out this frame, which is still zero at rest.
