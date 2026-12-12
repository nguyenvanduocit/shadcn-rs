# Steady list root cause: the per-frame owner hook (architect, 2026-12-12)

**Decisions.**
- D411: outputs only on change, the hooks removed, ADR-0054 proposed.
- D412: `Stick`.
- D413: a request retires only into an anchor derived from placement.
- D414: the dirty worklist.
- D415: #33 superseded, and #35 closed by rule on the LIST-OUTPUTS generator evidence.

**Issues.**
- #33 resolved as superseded.
- #35 acceptance criteria refined.
- #1095: failure class 57, architect.
- #1096: the budget consult, performance-dx-lead, linked to 646 and 724.

**ADR.** [ADR-0054](adr/0054-a-list-publishes-what-it-laid-out-and-calls-no-owner.md), proposed.

Scope: research and design for issue 1089 (the remainder of 922), the stale-anchor finding of STEADY-LIST-HOOK r1
(Codex), and a close-or-schedule call on #33 and #35. No source was edited. Budgets are the performance-dx-lead's
(D333). This note proposes them; it does not set them.

User-visible goal: a chat thread or a list of millions of rows costs nothing while it is still, and costs only what
changed while it moves. A request to go to a row leaves the list where the screen shows it, not where it was asked.

## 1. The system model

### What the after-layout owner callback is

There are two public persistent hooks:
- `ListState::on_layout(Fn(&ListLayout) -> bool)` (crates/gui/src/list/virtual_list.rs:2269-2283);
- `ScrollHandle::on_layout(Fn(&ScrollLayout) -> bool)` (crates/gui/src/scroll.rs:961-975).

The frame loop calls them on every pass of every drawn frame, for every tracked handle. It does this whether or not
anything was laid out:
- `lay_out_once` calls `after_layout(frame)` (crates/gui/src/app.rs:1108-1160);
- that call iterates all `frame.handles` (app.rs:2129-2150).

The list's own engine step, `ListState::laid_out`, is registered through `on_layout_built` (virtual_list.rs:1661) and
does three things in order:
1. it measures rows into the `ExtentTree`;
2. it moves the anchor;
3. it decides whether the window moves, and then calls the owner (`call_layout_owner`, virtual_list.rs:447-460, 3107).

STEADY-LIST-HOOK added a geometry stamp cache, so a settled list skips steps 1 and 2 (virtual_list.rs:2836-2851).
The owner is still called on every pass, because the engine cannot see what the owner reads.

### What owners use it for (every caller in the workspace)

| Need | Callers | What it is, really |
|---|---|---|
| Anchoring a row at an edge with a margin, held while its reply grows; the end space that lets it get there | message_scroller `hold_settle`/`place`/`set_end_space` (crates/shadcn/src/message_scroller.rs:472-488, 606-635) | A scroll **policy** the engine could own |
| Stick to bottom, released by the reader's scroll and re-armed at the end | message_scroller `sync_follow`/`update_mode_from_scroll` (:516-537); chatcn `reasoning.rs:494-512` and `ansi_output.rs:721-739` (the same code twice); `hero_terminal_agent.rs:247-266` | A scroll **policy**. The list already half-owns it (`follow_tail`, `pinned`, `EndHold`) |
| "Can scroll up / down" flags, scrollbar metrics | message_scroller `commit_scroll_state` (:492-514); primitives `select.rs:529-547` (scroll buttons); `scroll_area.rs:559-583, 631-636` | A **pure function** of (top, viewport, extent) |
| Which rows are visible, and the current anchored turn | message_scroller `sync_visibility` (:540-569) | A **pure function** of the laid-out rows and row metadata |
| Reacting to user intent (`wheeled`) | message_scroller `laid_out` (:370-372) | An **event**, once per gesture |
| Reveal on focus move or keyboard highlight | `scroll_area.rs:563-573`, `select.rs:543-546` | A **one-shot request**, already engine-held (`scroll_into_view`) |
| Positions of keyed children | chatcn `follow_mode.rs:231-244` | A **pure function** of `ScrollHandle::layout()`, which is already tracked (scroll.rs:933-940) |

Nothing in the table needs to run on a frame where nothing changed.

### Why "may read anything" forces a call every frame

A skip is sound only if the engine can prove that the callback's inputs did not change. The callback is a
`Fn(&ListLayout)` closure, and it can read state the engine cannot see:
- a captured `Cell`;
- `get_untracked()`;
- message-scroller's metadata closure, which the viewport holds and which reads `items` under `gui::untracked`
  (message_scroller.rs:1033-1037, read at :543-544).

The engineer's seeded test shows the case directly: a changed `Cell` under identical geometry. So the only sound rule
under today's API is "call it on every pass". Every skip-check task (STEADY-INSTR, SCROLL-COST, STEADY-LIST-HOOK)
tried to certify inputs it could not enumerate. Each review then found one more input, most recently the stale anchor
in §4.3.

**Is the API shape the root cause? Yes, together with the frame loop.** Two things combine:
1. **The API admits opaque reads.** It is a persistent, imperative, per-frame hook in an engine whose contract is
   "a read invalidates one phase of one node". That makes the hook ADR-0026's `on_updated` under another name.
   ADR-0026 deleted `on_updated` "because nothing updates" (docs/adr/0026-a-component-runs-once.md:169-172), but the
   list and scroll hooks survived.
2. **The engine schedules post-layout work by iterating all handles, not a worklist.** So even a hook-free handle
   pays a visit and a stamp comparison every frame.

Either cause alone keeps some per-frame cost. Together they make zero-at-rest impossible to prove.

## 2. Peer evidence

### Jetpack Compose LazyList: state that readers track

**Rule.**
- The scroll position is snapshot state: `index` and `scrollOffset` are `mutableIntStateOf`
  (`references/androidx/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/lazy/LazyListScrollPosition.kt:32-36`).
- The layout result is published as state that readers subscribe to:
  - `layoutInfoState` (`.../lazy/LazyListState.kt:267-285`);
  - `canScrollForward` and `canScrollBackward`, with structural equality (`LazyListState.kt:531-534`);
  - all written once per measure, in `applyMeasureResult` (`LazyListState.kt:658-711`).
- A reader is whatever composition, `derivedStateOf` or `snapshotFlow` read the state. There is no layout callback.
- A measure runs only when something invalidated it:
  - `measurementScopeInvalidator` (`LazyListState.kt:452`);
  - `ObservableScopeInvalidator` (`.../lazy/layout/ObservableScopeInvalidator.kt:26-40`).
  So a still list does no list work at all.
- **A request is a start position, not an anchor.** `requestScrollToItem` → `snapToItemIndexInternal`
  (`LazyListState.kt:469-505`) → `requestPositionAndForgetLastKnownKey` (`LazyListScrollPosition.kt:71-86`). The KDoc
  says plainly that the measured result replaces it when the item is too small or there are "not enough items to fill
  the viewport". `updateFromMeasureResult` overwrites index, offset and key from what was laid out
  (`LazyListScrollPosition.kt:51-64`).
- The key-based anchor follows data edits (`LazyListScrollPosition.kt:95-105`).

**Known bugs and pitfalls.**
- `layoutInfoState` uses `neverEqualPolicy()` (`LazyListState.kt:268`), so every remeasure notifies every reader,
  even when nothing a reader uses changed.
- The KDoc warns this can cause "potential performance issues including infinity recomposition loop"
  (`LazyListState.kt:274-283`) and tells authors to wrap reads in `derivedStateOf`. The pitfall is in the API shape:
  coarse state with no equality.
- Lesson: publish with equality, and give fine-grained outputs plus a derive helper.

### Flutter: corrections inside layout, change-driven notifications

**Rule: offset corrections are layout's job, not a listener's.**
- `RenderSliverList` places rows by dead reckoning and returns `SliverGeometry(scrollOffsetCorrection: ...)` when the
  reckoning is inconsistent (`references/flutter/packages/flutter/lib/src/rendering/sliver_list.dart:20-27, 145-158`).
- `RenderViewport` loops `_attemptLayout` → `offset.correctBy`, with a cap of 10 cycles per child, and fails loudly
  past the cap (`.../rendering/viewport.dart:1716-1758`).
- `correctBy` and `correctPixels` change pixels **without** notifying listeners
  (`.../widgets/scroll_position.dart:438-465`).

**Rule: listeners hear only real changes, after the frame.**
- `applyContentDimensions` compares extentBefore, extentInside and extentAfter with the last metrics
  (`_isMetricsChanged`, `scroll_position.dart:634-642`).
- It schedules a `ScrollMetricsNotification` only on a change, on a microtask after the frame
  (`scroll_position.dart:645-684, 1085-1095`).
- A still `ScrollView` notifies nothing.

**Known bugs.**
- Flutter has no general scroll anchoring for content that changes above the viewport. Chats use `reverse: true` or a
  `center` key.
- Notifications arrive after the frame, so a listener's reaction shows one frame late. That is the lag our hook was
  built to avoid; our design keeps same-frame feedback (§4.1).
- The vendored copy has no tests, so no bug-linked test is cited.

### GPUI (Zed) `list`: engine-owned follow, input-driven handler

**Rule.**
- The logical scroll top (`ListOffset`, item index plus offset in item) is the anchor.
- Follow-tail is engine state, `FollowState::Tail { is_following }`
  (`references/zed/crates/gpui/src/elements/list.rs:96-147`). It is engaged in `layout_items` when following
  (`list.rs:1052-1065`) and disengaged by a user scroll (`list.rs:902-904`).
- The app's `set_scroll_handler` (`list.rs:541-546`) runs only from `scroll()`, that is, from input
  (`list.rs:867-920`, call at 906-918). It never runs per frame.

**Known bugs.**
- Because the handler is input-only, a visible range that changes through growth or a data edit is never reported.
  An event-only design misses changes that do not come from scrolling.
- Bug-named tests show where the follow policy and the anchor broke:
  - `test_remeasure_then_scroll_does_not_revert_scroll_position` (`list.rs:2828`);
  - `test_scrollbar_drag_with_growing_content` (`list.rs:3201`);
  - `test_follow_tail_disengages_on_user_scroll` (`list.rs:3111`);
  - `test_follow_tail_reengages_when_scrolled_back_to_bottom` (`list.rs:3362`);
  - `test_follow_tail_reengagement_not_fooled_by_unmeasured_items` (`list.rs:3417`).
- These are the cases the engine policy must carry (§4.2). They also match our class 37 (MSG-SCROLL r1).

### Chromium ScrollAnchor: the reference for anchoring

**Rule.**
- Anchoring work is queued only when layout touches the scroller. `NotifyBeforeLayout` finds or keeps the anchor and
  enqueues it (`references/chromium/third_party/blink/renderer/core/layout/scroll_anchor.cc:622-660`).
- `Adjust` runs after layout only if queued (`scroll_anchor.cc:722-768`). A still page does nothing.
- An explicit scroll **clears** the anchor (`.../core/paint/paint_layer_scrollable_area.cc:541-545`). The next layout
  selects a new one from what is in view (`FindAnchor`, `scroll_anchor.cc:401`).
- The anchor is therefore always derived from the offset actually applied, clamped or not. It is never carried over
  from the request.
- Adjustments are rounded the way paint snaps (crbug 610805, `scroll_anchor.cc:662-668`). An anchor-disabling style
  change (SANACLAP) suppresses one adjustment and clears the anchor (`scroll_anchor.cc:730-760`).

**Known bugs and their tests** (`.../layout/scroll_anchor_test.cc`):
- clamping and anchoring interact: `FlexboxDelayedClampingAlsoDelaysAdjustment` (:425-454),
  `FlexboxDelayedAdjustmentRespectsSANACLAP` (:456-488), `ClampAdjustsAnchorAnimation` (:1126-1163);
- lifetime crashes: crbug 1413945 (:1165), 1443633 (:1427), 471610993 (:1459).

### The port's own source: shadcn React message-scroller

The reference component is **change-driven**:
- `onScroll` (`references/shadcn-ui/packages/react/src/message-scroller/components.tsx:227`);
- a `ResizeObserver` on the viewport and one on the content, coalesced into rAF (`components.tsx:195-216, 285-306`);
- a `MutationObserver` on child-list edits (`components.tsx:263-283`);
- an `IntersectionObserver` for visibility, which is created only when something subscribes to visibility
  (`hasListeners`, `use-message-scroller-controller.ts:626-668`).

Its own performance note says scrolling does not dirty layout, and that its cost is per change
(`PERFORMANCE.md:41-56`). Our port mapped all four observers onto one per-layout callback (message_scroller.rs:18-21).
That mapping turned zero-at-rest into always-on.

## 3. Mental models, each applied

- **First principles: what does an owner need to know, and when?**
  - the reader's intent, once per gesture;
  - the rows in view and the edge flags, when they change and before paint;
  - the data, when it changes (already an effect);
  - a placement that has settled.
  None of these occurs on a still frame. *Change:* every owner input becomes a tracked output or an event, and the
  per-frame slot goes.
- **Inversion: how would zero work at rest hold by construction?** No code path may iterate lists or handles per
  frame, and owner code may run only because a value it read changed. Then "zero at rest" is the reactive graph's
  ordinary guarantee, which the cold check already refers, not a skip check that must enumerate inputs. *Change:* the
  frame visits a dirty worklist of handles, and owners become `watch`/`Computed` on outputs that only change on a
  real difference.
- **Make invalid states unrepresentable.**
  - *Change 1:* replace `anchor` plus `request: Option<Request>` with `Position::{Asked(Request), Held(Anchor)}`. A
    request leaves `Asked` only by becoming `Held(anchor derived from this pass's placement)`, so "request gone, anchor
    still the asked row" cannot be built.
  - *Change 2:* message-scroller's `Mode`, the list's `follow`, `pinned`, `to_end` and `EndHold`, and the owner's
    end-space writes are six latches that class 37 has already bitten. They become one engine enum, `Stick`.
  - *Change 3:* the API offers no persistent hook. The type that allowed opaque per-frame reads no longer exists.
- **Chesterton's fence: why `on_layout` exists.**
  1. Same-frame feedback: an anchor or end space is laid out before paint, as with Chrome's ResizeObserver step.
  2. A channel for wheel intent.
  3. It was built under the re-rendering model (ADR-0014 L10), where there was no change-driven channel.
  *Change:* keep (1) and (2), and drop only the every-frame call. Effects on outputs run inside the hook step and send
  the frame back for another pass, as today; wheel intent becomes a tracked counter and an engine release rule. (3)
  has been gone since ADR-0026.
- **Second-order effects on app authors (DX).**
  - Today each chat-like component reimplements stick-to-bottom (chatcn has the same `follow()` twice), with its own
    class-37 risks.
  - After the change, it is one call (`list.stick(Stick::End)` or `scroll.follow_end(true)`), and metrics are a
    `Computed`.
  - New risk: an effect on outputs that writes an input of the same outputs loops. It is bounded by `LAYOUT_PASSES`
    and reported at the cap with the effect's site, as Chrome reports "ResizeObserver loop completed with undelivered
    notifications" and Flutter reports the viewport cycle cap (viewport.dart:1740-1758).
  - Authors lose "read anything per frame". The existing component lints already ban captured `Rc<Cell>`
    (ADR-0026), so an owner that needs state was already required to make it a signal.
- **Second-order effects on the engine.** The gate sites `Site::ListLayout` and `Site::ScrollLayout` disappear. The
  fork and frozen rules for owners become the rules for effects (ADR-0028 rule 5, ADR-0036), so there is one
  mechanism instead of two.

## 4. Root-cause design (proposed ADR-0054, "A list publishes what it laid out; it calls no owner")

### 4.1 Outputs instead of a hook

**What `ListState` publishes.** Each output is a tracked read backed by a signal that the list's engine step writes
only when the value changed (`set_changed`, structural `PartialEq`):
- `view() -> ListView { width, viewport, top: f64, extent: f64 }`;
- `rows() -> Rc<[RowLayout]>`, the laid-out rows including pins, in data order;
- `stick() -> Stick`;
- `wheels() -> u64`, user scroll gestures, as `ScrollHandle::wheels`;
- `focused_row()`, which becomes tracked.

**Equality and laziness.**
- Unlike Compose's `neverEqualPolicy`, an equal value is not written, so it wakes no one.
- `ListState::derive(f: Fn(&ListView, &[RowLayout]) -> T) -> Computed<T>` is the `derivedStateOf` equivalent.
- A `Computed` is lazy, so an output nobody reads costs nothing (React's `hasListeners`).

**When owners run.**
- Owner reactions are `watch`/`Effect` on outputs.
- Because the runtime flushes effects at the write (crates/gui/src/reactive/runtime.rs:3155), they run inside the
  hook step, in the same frame, under the gate.
- If they wrote anything, the list step returns `true` and the frame lays out again (ADR-0026 frame step 5), as today.

**API changes.**
- `ListState::on_layout` and `ScrollHandle::on_layout` are deleted.
- `ScrollHandle::layout()` is already tracked (scroll.rs:933-940) and becomes the only way to read a scroller's
  geometry.
- `component::after_layout(f)`, ADR-0026's one-shot, stays as the escape hatch for "after this change is laid out, do
  X once". Being one-shot, it cannot cost anything at rest.

### 4.2 Policies the engine owns

```text
enum Stick {
  Free,                                         // the reader's place, kept by the key anchor
  End,                                          // follow the tail; the reader's scroll releases it
  Row { row, key, edge: Start|Center|End, margin, hold: UntilPlaced|WhileGrowing, then_end: bool },
}
```

**The list resolves `Stick` in its own engine step, on passes where its geometry or `Stick` changed:**
- the end space it needs: `max(0, target + viewport - extent)`, replacing message_scroller.rs:616-635;
- the anchor;
- releasing `UntilPlaced` once the row is measured and shown where it was asked;
- turning `WhileGrowing` into `End` when `then_end` is set and the row outgrows the room below
  (message_scroller.rs:480-484).

**The engine's transition rules:**
- A user wheel, drag or keyboard scroll sets `Free`. This is GPUI's `stop_following` and Chromium's explicit-scroll
  clear.
- Reaching the end with `follow` on sets `End` again. GPUI covers this in
  `test_follow_tail_reengages_when_scrolled_back_to_bottom`, and class 37 requires every transition that restores the
  reason to set the latch again.
- A programmatic command replaces the `Stick`.

**`ScrollHandle::follow_end(bool)`.** It wraps `EndHold::Persistent` plus the same release and re-arm rules, for
non-virtual scrollers (chatcn `follow()`).

**Message-scroller expressed in these terms:**

| Today (inside `laid_out`) | After |
|---|---|
| `user_scroll_intent` on `l.wheeled` | Engine release rule. `Mode` reads `list.stick()`. |
| `apply_content_change` on the next layout | The data effect (message_scroller.rs:1040-1049) issues commands at data time: an anchored turn added → `stick(Row{.., Start, margin + peek, WhileGrowing, then_end: auto_scroll})`; a prepend → nothing (the key anchor holds); the first data → the default position as a `Stick` or a request held until laid out |
| `handle_resize` | Nothing: `End` and `Row` re-place in the engine step |
| `commit_scroll_state` → `scrollable` | `derive(|v, _| ...)` with `edge_threshold`, and `stick() == End` masks `end` |
| `sync_visibility` with untracked `anchor_of` | `derive` over `rows()` and an anchor index (a sorted `Rc<[u64]>` signal kept up to date by the data effect: appends push, prepends shift, a replaced last updates). Lookup is O(log n) plus the window, and it reads metadata through tracked `items`. |
| `autoscrolling` on a follow move | `watch(list.view().top)` filtered to moves while `stick() != Free`, plus the existing `clock::after` timer |
| `place`, `set_end_space`, `hold_settle`, `sync_follow` | Deleted (engine) |

### 4.3 Anchoring made correct (closes the stale-anchor class)

**Today's code path.** When a request is pending, anchor reconciliation is skipped (virtual_list.rs:2889-2895). The
request is then cleared (:3054), and the anchor is rewritten only for a centred or bottom request (:3049-3053). A plain
request that clamped (row 98 asked, row 90 shown) keeps `anchor.row = 98`. The pass is then certified as settled
(:3089-3104) and reused forever (:2850). Codex reproduced it in `resting_clamped_anchor`: the cached anchor is row 98
with no key; a fresh measurement gives row 90 with key 90.

**Rule, from Compose and Chromium.** A request is a start position. Its retirement *is* the derivation of the anchor
from the placement the pass actually applied:
- `Position::Asked(r)` → `Position::Held(layout_anchor(children, y))` in the same write;
- the key comes from the built row, never from the request;
- `SettledLayout` can be built only from a `Held` position derived in that pass.

**The same rule covers the other skipped branches.** `unpinned` and `aligned` (:2890-2891) also leave the anchor
unreconciled. The invariant is stated once: *at the end of every settled pass,
`position == Held(anchor_of(presented offset))`, or `Asked` with an unmeasured or unplaced target*. The referee (§5)
judges it after every step. With the worklist (§4.4), nothing reconciles later, so correctness at retirement is the
only correctness available.

### 4.4 Zero work at rest by construction

**The worklist.**
- `after_layout(frame)` iterates a **dirty worklist** of handles, not `frame.handles`.
- A handle joins the worklist when one of these happens:
  - `ScrollHandle::laid_out` changes `laid` (scroll.rs:1060-1075 already compares);
  - a compositor scroll or wheel adds to it (`added`, `poke`);
  - `reach` changes;
  - a list write or plan bumps its `version`;
  - a `Stick` or request is written.
- These writes are the complete set: geometry reaches the handle only through layout of its container, and input only
  through these writers.

**What this changes.**
- At rest the worklist is empty: 0 handle visits, 0 list steps, 0 owner runs.
- No stamp comparison runs either. STEADY-LIST-HOOK's `SettledLayout` cache becomes redundant and is deleted. In debug
  builds, a check could keep it as a referee: "visit all and compare outputs".
- This is sound only after §4.1 removes opaque owners, so it lands last.

### 4.5 Budgets (performance-dx-lead to confirm; hot path)

**At rest (deterministic counts, proposed as ratchets).** Proposed `STEADY_LIST-MEASURE` fields:
`owner_runs 0`, `handle_visits 0`, `list_steps 0` on message-scroller and on 1,000 and 100,000 rows.

**Expected steady instructions on message-scroller (estimate, to be measured):**
- 270,342 minus `list_user` 86,701 minus handle and stamp visits (a few K) is about 180K;
- `focus::node_of` (52,961, issue on POINTER-SCOPE) is outside this design; with it fixed, about 130K, under the D333
  line of 320K.

**On a scroll frame:**
- equality checks cost O(window rows), about 40, plus `derive` recomputes for read outputs only;
- this replaces a callback that ran unconditionally, so scroll-frame instructions should not rise;
- a rise of more than 5% on a scripted scroll is evidence against the design (§4.8).

**The 18 ms script p95 and the 24 commit-allocation cap are not this design's to meet.**
- Script p95 is whole-frame wall time over script frames, cold caches included. Its readings swing 22-48 ms with load
  (docs/m10/list-bench-recheck.md). The owner callback is about 30 µs of it.
- Peak commit allocations of 660 are issues 646 and 724 (ENGINE-COMMIT). The steady-frame allocations are already 9
  after STEADY-LIST-HOOK.
- Both need a quiet-machine phase attribution of the script frames, owned by the performance-dx-lead.
- This design removes the per-frame owner and handle cost and the allocations in it. It must not be credited with,
  or blamed for, those two numbers.

### 4.6 #33 and #35

**#33 (list/view.rs worker): does not fit. Recommend closing as superseded.** The issue text is outdated:
- The worker is one per `Views` (the start payload is `to.take()` once, view.rs:374-386), not one per request.
- It is started through `crate::port::app_thread` (view.rs:380-383), so field replay owns it.
- It ends with its owner, and a check asks nothing of it (view.rs:367-369).

The remaining point is D083 admission for `gui::spawn` from another window's release, which ADR-0038 governs. It has
no app-visible defect and no link to steady frames. If the owner wants scope-owned cancellation in the same shape as
`gui::spawn`, that is a port-admission ADR question for the port owner, not list work.

**#35 (duplicate keys and the focused row): does not fit the design. Close by rule after one generator edit.**
- Duplicate keys are ordinary wrong app code, already reported in debug builds.
- The engine's duty under the threat model is to stay deterministic and cold-equal, not to keep focus on the second
  occurrence.
- Keying slots by occurrence in the whole source would cost O(n) per window and fight ADR-0026's occurrence rule.
- Fold it into task 2's generator: emit duplicate keys at a small rate, and have the referee assert cold equality and
  replay determinism of focus and anchor (not a specific row). Close #35 with that seed range as evidence.

### 4.7 Migration and task split (one writer at a time, D340)

| # | Task | Lane, cap | Engineer | Scope |
|---|---|---|---|---|
| 1 | **STEADY-LIST-HOOK r2** (its own finding, within its cap) | engine, 3 | current engineer (codex 6.2-astra high) | `Position::{Asked, Held}`, retirement derives the anchor from the placement, `SettledLayout` only from `Held`. Red test: Codex's `resting_clamped_anchor`, plus a generator step for clamped, centred, bottom, unpinned and aligned requests. Then merge 923 and the geometry cache. |
| 2 | **LIST-OUTPUTS** | engine, 3 | **gpt-6.3-astra xhigh** | gui only. Outputs (`view`, `rows`, `stick`, `wheels`, tracked `focused_row`), `derive`, the `Stick` policy with its transition rules and end space, `ScrollHandle::follow_end`. `on_layout` stays for now (marked for removal in the ADR as a temporary boundary removed by task 4). Research: this note. Failure-class tests: 1 (panicking effect on an output), 2 (an effect writing a `Stick` during publication), 3 (owner disposed with an effect queued), 9 (metadata-only edit), 11 (referee, §5), 13 (owner runs per step), 37 (release, re-arm, outgrow), 57 (new, §5). Generator: owner-output and anchor referee, duplicate keys (#35). |
| 3 | **LIST-OUTPUTS-PORT** | port, 2 | codex 6.2-astra high | message-scroller per §4.2; primitives `select` (buttons from `derive`, rows read directly, reveal as a request) and `scroll_area` (metrics from `derive`, focus reveal as a `watch(focused_row)` → `scroll_into_view`). Scenarios plain and cold; verdict on message-scroller, select and scroll-area. Stops and files an issue if it needs an engine change. |
| 4 | **ON-LAYOUT-REMOVE** | port, 2 (EM may call it engine, because it deletes two gate sites) | codex 6.2-astra high | Delete `ListState::on_layout`, `ScrollHandle::on_layout`, `Site::ListLayout` and `Site::ScrollLayout`. Move 14 chatcn sites (`follow()` → `follow_end`, metrics → `derive`, keyed children → `watch(scroll.layout())`), gui-pbt, and the gui tests that used `on_layout` as a probe: their gate assertions become the same assertions on a `watch` effect. **The PM confirms that chatcn caller updates are allowed while chatcn is paused.** |
| 5 | **HANDLE-WORKLIST** | engine, 3 | **gpt-6.3-astra xhigh** | §4.4. Delete the stamp cache. `STEADY_LIST-MEASURE` ratchets in tools/measures.txt. A broken variant that leaves wheel `added` out of the dirty sources must be caught. |
| 6 | Bench and budget | performance-dx-lead | — | Quiet-machine bench on message-scroller, phase attribution of script p95, and the call on 646 and 724. |

Task 1 runs now. Tasks 2 to 5 run in order. A task's review may overlap the next engineer only when the next task
does not edit the files under review.

### 4.8 Evidence that would show the design is wrong

- **A real owner need that `derive`, `watch` on outputs, `Stick` and one-shot `after_layout` cannot express.** Task 3
  or 4 files it as an issue and does not reintroduce a hook.
- **A one-frame lag.** An anchored turn or follow lands a frame later than today, counted in scenario frames-to-settle
  and in verdict.
- **Effect cascades.** Effects on outputs reach the `LAYOUT_PASSES` cap in ordinary use (stranded frames above 0 in
  the generator).
- **Scroll-frame cost.** Instructions on a scripted scroll rise by more than 5%, or allocations per scroll frame rise,
  because of publication.
- **An incomplete worklist.** The worklist misses a dirty source that the cold or "visit all" referee catches, and the
  sources turn out not to be enumerable. Then §4.4 falls back to visiting handles whose container was laid out this
  frame, which is still zero at rest.

## 5. The referee lesson

Every earlier attempt checked the list against its own rule:
- the stamp versus the stamp;
- `ListLayout` versus `ListLayout`;
- the anchor computed by `layout_anchor` versus itself.

The clamped-request bug passed because the referee never derived the anchor from what was shown. The referee must
compute independently:

- **Anchor.**
  - From the frame tree, not the list state: the scroll container's presented offset, and the laid-out row nodes'
    bounds and keys.
  - From a data-coordinate model: the test's own row-height function and key function.
  - The expected anchor is the first row whose laid-out bottom is past the viewport top. Its offset is the viewport
    top minus the row's top, and its key is the model key of that row. That is Chromium's "derive from what is in
    view" rule, written in the test.
  - It is judged after **every** step, including steps that are a clamped request, a centred or bottom request, an
    unpin, an aligned opening, a height change above the anchor, and a prepend.
  - It never calls `layout_anchor`, `compute_at` or `ListLayout`.
- **Owner outputs.**
  - The model computes the expected `view`, `rows`, edge flags and visibility from its own positions, and compares
    them with the published signals after every step.
  - **Owner runs are counted exactly:** they must equal the number of steps where the model's output changed. This
    catches a stale skip (fewer runs) and steady work (more runs) with one assertion.
  - Steps include metadata-only edits (an anchor flag flips on a row in view, with identical geometry): visibility
    must change, and geometry outputs must not.
- **Broken variants that must be caught:**
  - retire a request without deriving the anchor (today's bug);
  - publish without equality;
  - read metadata untracked;
  - leave wheel input out of the worklist;
  - release `Stick::End` on a programmatic scroll.
- **Proposed new failure class 57, "a skip certified by inputs the engine cannot observe."** When a skip or cache
  claims that a callback's inputs are unchanged, can the callback read anything outside what the certificate
  compares (an untracked read, a captured cell, another object's state)? If so, the skip is unsound by construction.
  Remove the opaque reads; do not add more compared inputs.
  *First example: STEADY-LIST-HOOK r1, where the owner read a `Cell` under identical geometry, and the stale anchor
  certified before reconciliation.*
  The number is provisional; 50-56 are reserved by ADR-0052 and ADR-0053.
