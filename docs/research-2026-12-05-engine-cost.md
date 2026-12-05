# Research: steady-frame and per-row cost (ENGINE-COST, 2026-12-05)

Task ENGINE-COST (D219), issues 83, 73, 271, 124, 249, 250, 293, 310. refx was down (MCP `refindex`
not on PATH), so peers were read with grep. Counts below are deterministic (`gui::heap` counting
allocator, `FrameReport.bindings`), taken at HEAD 77b755be with other sessions' uncommitted gui edits in
the tree.

## 1. What the counts say

| Interaction | Count at HEAD | Phase | Command |
|---|---|---|---|
| select open, n=10 / 1000 | bindings 23 / 2003 (2n+3); frame_alloc 434 / 29943 | build (bindings) | `cargo test -q --release --locked -p shadcn --test slice_measure -- --ignored --nocapture --test-threads=1` |
| select close, n=10 / 1000 | bindings 23 / 2003; frame_alloc 214 / 14428 | build (bindings) | same |
| options mount n=1000 / 10000 | bindings 4005 / 40005 | setup of every option | same |
| one row appended to an unstyled `each` of n = 16 / 256 / 1024 / 4096 | thread 103 / 117 / 125 / 133; built 49..55, recorded 37..61, committed 15 | record_all + tables | `cargo test -q --release --locked -p gui --test engine_cost append_split -- --ignored --nocapture --test-threads=1` |
| steady frame, still page | thread 1 (built 1) | build | `... --test engine_cost steady_split ...` |
| steady frame, one spinning 16 px box | thread 167: built 4, recorded 7, committed 156; bindings 0 | commit (compositor/GPU) | same |
| docs sort / filter (issue 293) | bindings 406 / 1197 = the 2026-12-02 baseline | - | `cargo test -q --release --locked -p shadcn --example docs docs_measure -- --ignored --nocapture --test-threads=1` |
| data/accordion (issue 310) | bindings 3 = baseline | - | `cargo test -q --release --locked -p shadcn --test data_measure -- --ignored --nocapture --test-threads=1` |

Root causes:

- **(b1) A per-row read of one shared "which one" value.** Each select option's `background` and
  `text_color` bindings call `Select::is_highlighted(&v)` (crates/shadcn/src/select.rs, the `lit`
  closure in `SelectItem::finish`), which reads `ListCore.highlight`, one
  `Signal<Option<(usize, T)>>` (crates/primitives/src/listbox.rs:593, read at :688). Any highlight
  write (open highlights the anchor, close clears it, every arrow key and hover) dirties every row: 2n
  bindings. The same shape is in menus (crates/primitives/src/menu.rs:597 reads
  `gui::focus::focused()` per row), command (command.rs:804) and tree (tree.rs:488). An arrow key in
  a 1000-row menu re-runs about 2000 bindings. This is the R6 "per-row work in a long list" fault.
- **(b2) A structural change re-walks the whole frame in paint.** `Painter::record` falls back to
  `record_all` whenever the frame was rebuilt (paint.rs `record`, `Since::Rebuilt`), and `tables`
  rebuilds the hit, scroller and moving tables for every node (paint.rs `tables`), then
  `keep_compositing` rebuilds `TableIndex` (compositor). Work is O(n) per append; allocations grow
  log n because `hits` starts as `Vec::new()` each record and the index maps grow without capacity
  (temporary markers in `record_all`: the `tables` and `keep` segments account for all the growth,
  13 -> 29 and 7 -> 15 allocations from n=16 to n=4096).
- **(a) Animated steady frames allocate in the commit.** A single compositor-animated box costs 156
  allocations per steady frame in the commit phase (headless target composes and draws inline), with
  0 bindings. The commit is `target.commit(...)` in app.rs and the compositor/GPU modules.
- **(c) 293 and 310 no longer reproduce.** Both rose on in-progress trees; every scoreboard row since
  2026-12-04 and the run above show the baseline numbers. The decisive numbers, copied here because
  the logs are gitignored:
  - `docs/m10/measures.tsv`, the last rows off the baseline: `2026-12-03 02:26 c748bbd7 docs/sort
    bindings 571`, `docs/filter bindings 1692` (lines 45797, 45801); `2026-12-03 01:31 7ffa181c
    data/accordion bindings 4` (lines 44001, 44318). Every later row is at the baseline, ending with
    `2026-12-05 15:37 adac1364 docs/sort bindings 406`, `docs/filter bindings 1197` (lines 51870,
    51874) and `data/accordion setups 0 unmounts 0 bindings 3 key_reads 0` (lines 51755-51758).
  - The run at HEAD 77b755be (`docs/m10/engine-cost-triage.log`):
    `DOCS-MEASURE sort: setups 0 unmounts 33 bindings 406 alloc 14664`,
    `DOCS-MEASURE filter: setups 0 unmounts 99 bindings 1197 alloc 29904`,
    `DOCS-MEASURE navigate: setups 34 unmounts 42 bindings 388 alloc 15239`,
    `DOCS-MEASURE steady: setups 0 unmounts 0 bindings 0 alloc 13`,
    `DOCS-MEASURE dialog: setups 1 unmounts 2 bindings 27 alloc 3761`,
    `DATA-MEASURE accordion: setups 0 unmounts 0 bindings 3 key_reads 0`.

## 2. Peers

### Selector: per-key subscription to a shared value

- **Leptos** `references/leptos/reactive_graph/src/computed/selector.rs`. `Selector` keeps
  `FxHashMap<T, ArcRwSignal<bool>>` (:62-65); a `RenderEffect` on the source walks every key on each
  change and marks those equal to the new or old value (:95-110); `selected(&key)` creates the key's
  signal on first read and tracks only it (:120-133). Notification is O(1) per flipped row, but the walk
  is O(keys) per change, and keys are never removed unless the caller calls `remove`/`clear`
  (:137-146), so a list that scrolls through a million values keeps a million signals.
- **Vue Vapor** `references/vue-minor/packages/runtime-vapor/src/apiCreateFor.ts:683`
  `createSelector`. A `Map<key, opers[]>`; on change it runs the old key's opers and, after the list
  patch (`queuePostFlushCb`), the new key's: O(2) (:675). Each row registers in its own scope and
  deregisters on scope dispose (:731-743); a bulk reset bumps a generation so late deregisters are
  no-ops (:744-748). Tests: `__tests__/apiCreateSelector.spec.ts` "selector runs after list updates when
  value changes first" (:53), "coalesces selector source changes before post-flush" (:132),
  "fast-reset path" (:173).

Rule to adopt: **registration in the row's setup, teardown with the row's scope, O(1) lookup by key on a
write, and the flip done by the writer** (no effect between the write and the rows, so no extra phase
and no late write). From Vapor: per-row registration and scope teardown (Leptos's leak avoided). From
Leptos: the flag is an ordinary signal, so the engine's existing dependency tracking, fork copy and
cold check see it with no new node kind. The gap neither covers: our highlight's key type is
`Clone + PartialEq` only, so the key must be the option's `FocusId` (every listbox-family option has
one), not its value. Proposed as D224 (api-dx: a public `gui` type and primitives read-by-focus methods).

### Allocation-free steady frames

- **GPUI** keeps two frames and swaps them: `mem::swap(&mut self.rendered_frame, &mut self.next_frame)`
  then `self.next_frame.clear()` (`references/zed/crates/gpui/src/window.rs:3883-3886`); `Scene::clear`
  clears every primitive vector and keeps its capacity (`references/zed/crates/gpui/src/scene.rs:68-80`).
  A repeat frame allocates nothing because every buffer it fills is last frame's.
- **Chromium** re-uses cached display items by client (`PaintController::UseCachedItemIfPossible`,
  `references/chromium/third_party/blink/renderer/platform/graphics/paint/paint_controller.cc:231`,
  and whole subsequences at :339), and a compositor animation never reaches the main thread: it writes
  the transform node in place (`TransformTree::OnTransformAnimated`,
  `references/chromium/cc/trees/property_tree.cc:197`) from `LayerTreeHostImpl::AnimateLayers`
  (`references/chromium/cc/trees/layer_tree_host_impl.cc:5281`).
- **Flutter** re-adds an unchanged subtree by handle (`builder.addRetained(_engineLayer!)`,
  `references/flutter/packages/flutter/lib/src/rendering/layer.dart:708`), so a steady frame does not
  rebuild layers it did not touch.

Rule for (a) and (b2): a steady or animated frame writes into buffers the previous frame owned (swap and
clear, GPUI), an animation writes one property node in place (Chromium), and the tables built per record
start from last record's capacity. Our painter already pools chunk displays (paint.rs `blank`/`reclaim`);
the compositor commit and the per-record tables do not.

## 3. Plan and what was built

1. (b1) Decided as D224 -> D225 -> D226 (architect). Built in r1: `gui::reactive::Selector<K: Eq + Hash +
   Clone>` (crates/gui/src/reactive/selector.rs): `set` writes the whole value and the old and new key's
   flags in one batch; flags are made on the first tracked `is`, unowned and disposed by the selector
   (its scope's release, or `dispose`); an amortised sweep on insert keeps the map within
   `max(16, 2 x live)`; a check reads the whole value and makes no live flag. Primitives `ListCore` keys
   its highlight by value (`T: Clone + Eq + Hash`, also on `Listbox`, `Select`, `Combobox`), with the
   index kept as a hint signal. Result (slice_measure): select open and close bindings 23 -> 5 at n=10 and
   2003 -> 5 at n=1000. Seeded referee: `reactive::selector::tests::seeded_selectors_match_a_full_recompute_after_every_step`
   (500 seeds), and the broken variant (a `set` leaving the old flag on) fails it
   (`the_seeded_referee_catches_a_set_that_leaves_the_old_flag_on`).
   Not built in r1: focus (`FocusHandle::is_focused`, `focused()`) on a `Selector<FocusId>` and the menu
   rows that read `focused()` (D225 point 5). Focus is an engine `Owned` value written in a commit
   (focus.rs `set_focus`), so moving it onto a selector also changes the window end and commit paths.
   The command rows read a windowed list, so they are bounded by the window already. Allocations on open
   and close still grow with n (29942 at n=1000): the dormant list is laid out and recorded whole as it
   opens, and its options are not windowed (the port-lane half of issue 271).
2. (a) Owner: the compositor/GPU session (crates/gui/src/compositor, gpu, app.rs). Target: 0 commit
   allocations on an animated steady frame; `engine_cost steady_split` pins it, bench `COMMIT_CAPS` drop
   with it.
3. (b2) Paint: `tables` keeps `hits`/`scrollers`/`moving` scratch with last record's capacity, and
   `TableIndex::of` sizes its maps; the structural O(n) walk itself needs incremental structure in
   `record` (ADR-0016 follow-up), a paint-area design step.
