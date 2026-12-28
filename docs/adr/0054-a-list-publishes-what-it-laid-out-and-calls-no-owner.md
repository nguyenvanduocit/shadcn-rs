# ADR-0054: A list publishes what it laid out, and calls no owner

**Status.** Proposed 2026-12-12 by the architect, for issue #1089 (the remainder of #922) and the STEADY-LIST-HOOK
r1 Codex finding (stale anchor).

Decisions:
- D411: outputs instead of hooks;
- D412: `Stick`;
- D413: a request retires into a derived anchor;
- D414: the dirty worklist;
- D415: #33 and #35.
- D427: `ListView::end_space` (#1107).
- D428: the hooks' whole surface, published at their timing.
- D429: the gesture output and `reveal_child`, through task SCROLL-OUTPUTS (#1113, #1114).
- D431: getters and commands read different things (class 60).
- D432: one snapshot at the pass cap, position kept apart from layout, one request slot per handle.
- D558: a list that wants another window or offset has up to eight passes, everything else four (#1249).
- D559: a frame at the pass cap reports what it leaves undone, not who wrote (#1244).
- D435: one follow tolerance, owned by the engine (FOLLOW-WITHIN, #1122).
- D436: enabling follow only arms; setters are judged against the last settled placement; one tolerance per scroller
  (class 61).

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
- A frame that reaches the pass cap reports what it leaves undone, if anything ("At the pass cap", rule 6).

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

### 2.6 The whole surface of the hooks, and its timing (D428, D429; issues #1107, #1113, #1114)

Each port off `on_layout` hit one more missing output:
- #1107: the end space was not published.
- #1113: `ScrollHandle::laid_out` published during placement, before the feedback scope opened.
- #1114: an edge wheel changed no geometry, so no published value changed.

The cause was that §2.1 listed only `ListState`'s outputs. It also assumed that because `ScrollHandle::layout()` was
tracked, it had the hook's timing. It did not. The hook's whole surface is stated here once.

**Timing (D428).** The hook ran inside `reactive::LayoutFeedback`, after every layout pass of the frame (up to
`LAYOUT_PASSES`; past it see "At the pass cap"), before paint, and after the list's own step. Returning `true` asked for one more pass in the same
frame. The rules that replace it:
- Every output below is published only in that step, on every pass, with an equality check.
- `ScrollHandle::laid_out` records the layout and marks the handle. It no longer bumps a tracked version during
  placement.
- Any write an effect makes inside the step marks the pass busy. That is the power `true` gave.

**The surface, mapped.** Each item is either an output with the timing above or an engine request.

| What the hook could see or do | Replacement |
|---|---|
| `ScrollLayout` `id`, `path`, `bounds`, `padding`, `offset`, `max`, `children` (key, bounds, `focus_within`) | `ScrollHandle::layout()`, published in the step |
| `ScrollHandle::offset()` | Tracked, from the same publication |
| `ScrollHandle::take_wheeled()` | Deleted. Use `wheels()` instead. |
| `ScrollHandle::wheels()` (was untracked) | A tracked counter, published in the step. It counts every accepted reader step, including steps clamped at an edge. An edge-only step marks the handle and requests a frame (D429). |
| `ScrollHandle::reach()` | Becomes `pub(crate)`. It is a compositor detail that owners must not observe. |
| A keyed child revealed once its geometry exists (`tree_chat`, `action_filmstrip`, `deck_generator`) | `ScrollHandle::reveal_child(key, Align)`. It is a request held until the child is laid out, then retired in the step into the clamped offset that pass applied (D413's rule). |
| Follow the bottom while content grows (`reasoning`, `ansi_output`, `research_progress`, `artifact_panel`, `agent_lanes`) | `ScrollHandle::follow_end` |
| Sync the other panes from the reader's gesture (`model_compare`) or from the offset ratio while leading (`response_compare`) | `watch(wheels(), layout())`. Writes to the other handles land in the same frame through the busy pass. |
| `ListLayout` `width`, `viewport`, `top`, `extent`, and the end space | `ListState::view()` |
| `ListLayout` `rows` | `ListState::rows()` |
| `ListLayout` `wheeled` | `ListState::wheels()` |
| Getters on `ListState`: `anchor`, `window`, `extent`, `offset_of`, `row_height`, `is_measured`, `viewport_height`, `end_space`, `follows_tail`, `is_at_end`, `focused_row`, `pinned`, `view_top` | Each subscribes to the publication its value comes from (the getter rule) |
| Returning `true` | A write by an effect in the step (D428) |

**Coverage.** The table was checked against all 23 caller files in the ON-LAYOUT-REMOVE brief:
- the 13 chatcn sources and `tests/it/workspace.rs`, which is the splitter API and out of scope;
- primitives `select` and `scroll_area`;
- shadcn `message_scroller`;
- gui-pbt;
- the gui tests and the internal tests.

Every observation and action those callers make is in the table.

**Peers.**
- Flutter publishes metrics only on a change (`scroll_position.dart:634-684`), and reports an attempt that moves
  nothing as an `OverscrollNotification` (`scroll_position.dart:373-395, 1068-1071`).
- Compose hands the unconsumed delta to `onPostScroll` (`NestedScrollModifier.kt:55-69`).
- Chromium fires `wheel` at an edge but no `scroll`.

Our single publication point in the same frame is the feedback step, which plays the role of Chrome's ResizeObserver
step.

**Getters and commands read different things (D431, amends the getter rule).**

*Getters* read the published snapshot, tracked. That is what the screen shows. The getters are:
- on `ScrollHandle`: `layout`, `offset`, `wheels`;
- on `ListState`: `view`, `rows`, `stick`, `focused_row`, `anchor`, `window`, `extent`, `offset_of`, `row_height`,
  `is_measured`, `viewport_height`, `end_space`, `follows_tail`, `is_at_end`, `pinned`, `view_top`, `len`.

*Commands* are every method that writes or requests:
- in gui: `scroll_to*`, `scroll_into_view`, `reveal_child`, `set_stick`, `splice`, `reorder`, `follow_*`,
  `set_end_space`;
- in primitives and shadcn: Select's `reveal_row` and `step`, and the like.

Rules for commands:
- A command runs its whole body untracked, through one command entry.
- It reads the live model: the current extents and length after this turn's splices, and the pending request slot.
  It never reads the published snapshot and never calls a public getter.
- If a command adds a dependency to the active subscriber, a debug check faults and names the command (class 60).
- A component command that needs geometry delegates to a gui command; it does not compute from getters.
- A write in the feedback step marks the pass busy only if it marks work: a layout or structure mark, or a list or
  handle request (#1101).

Peers make the same split:
- Compose: `scrollToItem` and `requestScrollToItem` write the scroll-position state, internal reads go through
  `Snapshot.withoutReadObservation`, and `layoutInfo` is the observable snapshot.
- Flutter: `jumpTo` acts on the live `pixels`, and listeners hear separate notifications.

**At the pass cap (D432, amended by D558).**

There are two caps. Everything shares `LAYOUT_PASSES` (4). A frame goes on past it, up to `LIST_PASSES` (8), only while
a list wants another window or offset. The list's layout step says so through `LayoutFeedback::ask_round`, the one
place that decides. "The last permitted pass" below is the fourth and each one after it, except in rule 2.

0. From the fourth pass on nothing is published, so no effect on a list's or a scroller's outputs runs there, and a
   writer cannot earn a pass. A list that settles in passes 5 to 8 is drawn where it belongs, and its readers hear of
   it in the next frame. Mounted hooks, focus rules and ended exits wait for the next frame too.
   A list still unsettled at the eighth pass is drawn as it is, and the next frame goes on. When it is cut in a state
   it was cut in before (its window, the window it wants, the rows' extent), it goes round: it keeps its window and
   asks for no frame until something changes (`Cuts`, Brent's cycle detection over the frames that were cut).
1. The last permitted pass publishes nothing to tracked readers. Its outputs are held as pending and published at the
   first feedback step of the next frame, which is scheduled at once (ADR-0026, "At the cap"). The presented frame,
   its bindings and the cold rebuild therefore all read the snapshot published before that pass. The cold check judges
   the frame normally against that snapshot.
2. Engine state never lags the frame. The last pass takes in its measurements and derives its anchor from its own
   placement (D413). A re-window it still wants at the eighth pass waits for the next frame; the pass never restores
   the old state.
3. Position is state; layout is a cache. The applied offset, the pending request and its generation live apart from
   the laid-out geometry, so `reset` clears the geometry and keeps them.
4. A `ScrollHandle` has one request slot, `Pending::{Offset, Reveal { key, align }, End}`, with a generation. A newer
   request replaces the older one whole. A replaced request's bookkeeping (`edge_request`, `jumped`) cannot touch it.
5. The thumb is one frame late at the cap by rule 1. That is consistent with the cold rebuild, and accepted.
6. A frame that uses its last pass is no fault; one that ends with work left over is reported (D559), as the incident
   `layout-feedback` with one of these words as its phase:
   - `list-window`: a list is cut while it wants other rows or another offset. Named by where its rows are declared.
   - `late-size`: a layout wrote a signal after the last layout that read it, as a row does that learns its height once
     its content is measured. Named by where the signal is made. This is how a list content with a provisional height
     is seen: it asks for nothing itself. A row built just outside the view counts too.
   - `scroll-request`: a request is still open.
   - `late-output`: publishing what was held (rule 1) changes something the capped frame drew. Known, and reported, at
     the start of the next frame, only if nothing above was. Named by the effects that wrote after the fourth pass or
     a later one, not by everyone who wrote in the frame. A reader that only takes note of the value is no report.
     It is judged by what publishing invalidates, not by comparing pictures. So a binding that reads the value and comes
     to the same result counts, as does one in another window; and one that something else had already made due by then
     is missed.

**One follow tolerance, owned by the engine (D435, amends D412 and D429).**

`Stick::End` becomes `Stick::End { within: f32 }`. `ScrollHandle::follow_end_within(px)` takes the same tolerance;
`follow_end(true)` means within 0.5 px.

One predicate, `at_end = max - offset <= within`, evaluated on the settled placement, drives all three transitions:
- a reader scroll that ends farther than `within` from the end releases the hold;
- a reader scroll that ends within it re-arms the hold;
- growth while held lands at the new end.

The predicate is also published as a getter, `ScrollHandle::at_end` and `ListState::is_at_end`. Components declare
the tolerance and read the engine's answer; they never compute their own:
- message-scroller passes `scroll_edge_threshold` and drops its re-request of `End`;
- chatcn's `follow_while` declares 2 px.

Peers agree on one tolerance for release and re-arm:
- GPUI re-arms within 1 px inside the list (`list.rs:1229-1235`);
- chatcn's Conversation uses one 64 px threshold for both;
- the shadcn React message-scroller exposes its threshold as a prop.

Task: FOLLOW-WITHIN (#1122).

*Amended by D436 (FOLLOW-WITHIN r1). These rules replace the `Stick::End { within }` and `follow_end_within` shape
above.*
1. **One end tolerance per scroller.** It is stored apart from the follow permission and the `Stick` policy:
   `ScrollHandle::set_end_tolerance(px)` and `ListState::set_end_tolerance(px)`, default 0.5 px.
   - `at_end` and `is_at_end` use it whether or not follow is on.
   - `follow_end(bool)` and `set_stick(Stick::End)` toggle only the permission and never reset the tolerance.
   - `Stick::End` carries no tolerance, and `follow_end_within` is removed.
2. **Enabling follow is a permission, not a move.**
   - Turning follow on arms the hold only if the last settled position passes the tolerance test. Otherwise the hold
     stays released until the reader returns within the tolerance.
   - It never scrolls. Jumping to the end is the command `scroll_to_end`.
   - This is failure class 61. GPUI snaps on set (`test_set_follow_tail_snaps_to_bottom`, `list.rs:3266`) because its
     app sets follow once. Ours is toggled from live state, so arming is judged, not acted on.
3. **Setter decisions use the last settled placement.** Every arm or release decision a setter makes (follow on or
   off, a tolerance change) is judged against the applied offset and the max of the last layout. It is never judged
   against a range that grew in the same update. Growth after that point is followed only if the hold was armed.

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
4. **SCROLL-OUTPUTS** (engine lane, cap 3, gpt-6.3-astra xhigh, D429): §2.6.
   - Red tests: the two repros in `crates/gui/src/scroll.rs`, plain and cold.
   - The owner-output referee is extended to plain scroll handles: edge-only wheel steps, requests triggered by
     geometry, and owner runs counted exactly.
   - Broken variants that must be caught: publishing at placement, an edge wheel that is not counted, a getter that
     does not subscribe.
   - Then ON-LAYOUT-REMOVE resumes as r2.
5. **ON-LAYOUT-REMOVE** (port lane, cap 2): delete both hooks and the two gate sites. Move the 14 chatcn call sites,
   gui-pbt, and the gui tests that probe through `on_layout`. Workspace check: no `on_layout(` on `ListState` or
   `ScrollHandle`.
6. **HANDLE-WORKLIST** (engine lane, cap 3, gpt-6.3-astra xhigh): §2.4. It reuses SCROLL-OUTPUTS' "publish only for
   marked handles" path.
7. **performance-dx-lead**: bench and attribution (#1096).

## 8. Revisit if

- An owner need cannot be expressed with `derive`, `watch`, `Stick` and the one-shot `after_layout`.
- An anchored turn or follow lands one frame later than it does today.
- Effects on outputs reach the pass cap in ordinary use.
- Instructions on a scripted scroll rise by more than 5%.
- The worklist's dirty sources turn out not to be enumerable. The fallback in that case is to visit the handles whose
  container was laid out this frame, which is still zero at rest.
