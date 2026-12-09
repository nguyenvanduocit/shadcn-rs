# GUI-MONO handoff: the erasure design (phase 3 to phase 4)

Task GUI-MONO, engine lane, cap 3. The canonical decisions are **D262** (owner: erase at the API edge, one build
mode), **D264** (architect: this design) and **D269** (architect: 1a redesigned, superseding D264's 1a part; see
"Revision D269" at the end). Inputs: [brief](brief-gui-mono.md), [measure](measure-gui-mono.md),
[research](../research-2026-12-09-gui-mono.md). Where this note and the decisions differ, the decisions win, and
D269 wins over D264. Shares below are of the measured mono-stats size estimate (41,516,807).

## The rule

A gui fn that is generic over a caller's closure (`F`, or a setter's fn item `W`) keeps only a **shell**: it
converts its arguments, makes exactly the allocations today's code makes, and calls one inner fn. All logic sits in
an **inner** that is generic only over value types (`T`, `E`, `R`, `K`, an engine-local type), never over `F` or
`W`. Three forms cover every site in this task:

- **G (guard).** A scope that only sets state and restores it on drop (`lend`, `allocating`, `bind_getter`,
  `outside_body`, `untracked`, `run_owned`, `BatchGuard`) is entered in generic code by a guard value
  (`let _lent = UserCode::enter();`), not by passing a closure. The closure forms stay for non-generic callers.
  No `dyn`, no runtime cost. This removes the multiplication at its source: today each closure defined inside a
  fn generic over `F` is a new type per `F`, and each pulls in the whole access chain again.
- **D (dyn, out-slot).** A closure the engine calls through a fixed path goes to a non-generic (or value-generic)
  fn over `&mut dyn FnMut(..)`. The shell keeps `Option<F>` and `Option<R>` and the thunk does
  `if let Some(f) = f.take() { out = Some(f(..)) }`. In-tree precedent: `dispatch_own`/`dispatch_erased`
  (`crates/gui/src/engine/turn.rs:202-217`). A stored handler is built GPUI `listener`-style
  (`references/zed/crates/gpui/src/app/context.rs:241-251`, `:931-938`): one `Rc` of one closure per `F`, whose body
  is one call into an `(E, R)`-generic fn taking `&dyn Fn(&E) -> R`. That keeps today's allocation count.
- **P (pair).** A bound setter keeps the closure `F` and the setter's fn item `W` in one `Rc<Pair<F, W>>` (one
  allocation, as `Rc<BoundWrite<R, W>>` is today). The per-`(F, W)` code is only one-line trait methods (`get`,
  `peek`, `watch`, `write`, `pair_id`, `retarget`); everything stateful is generic over `T` only. In-tree
  precedent: the `props!` fn item write (`crates/gui/src/styled.rs:56-63`).

Erase closures, not value types: an inner may stay generic over `T`, `E`, `R`, `K` (Floem accepts the same
per-event-type cost, `references/floem/src/event/mod.rs:95`; its store is non-generic,
`references/floem/src/view/state.rs:602-612`; iced boxes at once, `references/iced/widget/src/button.rs:138-154`).

## Invariants this task must hold (owner: architect)

1. **Same statements in the same order.** Erasure moves code, it does not reorder it. Every guard keeps its drop
   point: for example in `Signal::update` the `BatchGuard` still outlives `notify_forced`, and in `Signal::with`
   the batch guard still outlives the lend. Effects flush on guard drops, so the order is observable.
2. **Same allocations.** A shell makes the allocations today's code makes, no more. Each `-MEASURE` line keeps
   `setups`, `unmounts`, `bindings`, `alloc` and `frame_alloc` **identical**. `bytes` may move only by pointer
   width (a thin `Rc` that becomes a fat `Rc<dyn ..>`); explain any `bytes` change in the measure doc.
3. **`Mount::rebind` is not widened.** Today `rebind` reuses a cell only when `downcast::<BoundWrite<R, W>>`
   matches, that is, the same closure type and the same setter. After erasure it matches on `pair_id()`, the
   `TypeId` of the concrete `Pair<F, W>`, which is the same equivalence. A `T`-only match (any closure, any setter of
   the same `T`) is **prevented**. It would only save allocations, it changes `alloc` counts and setter identity, and
   a build-cost task must not carry a behaviour change. Propose it separately as an engine-lane task if wanted.
   `retarget` swaps the def in place and allocates nothing; `rebind` still clears `last` (and the source's `wait`
   is re-watched by `prepare`, as today).
4. **`#[track_caller]` stays on the public shell.** The shell reads `Location::caller()` once and passes the
   `&'static Location<'static>` to the inner as an argument. `#[track_caller]` never sits on an inner that is
   reached through `dyn` or a closure, because it does not propagate there. Sites: `IntoValue::into_setting`
   (`value.rs:74,154,180`), the `props!` setters (`styled.rs:54`), `Computed::new` (`computed.rs:70`),
   `Computed::with`/`get` (`:147,:186`), `Effect::new`/`watch` (`effect.rs:23,97,128,145`), `untracked`
   (`reactive/mod.rs:146`), selectors and collection (`selector.rs:90-107`, `collection.rs:179-234`).
5. **Lint sites move with the statement they cover.** The `#[expect(.., reason)]` attributes go with their code,
   so an expectation left unfulfilled fails clippy. (D269: the `unanswered` fault that D264 added for 1a goes, with
   `access_dyn`.) A fault moved out of line keeps its message and its `#[expect(clippy::panic, reason)]`; it moves,
   it is not added. No new `panic`/`expect` site is allowed. The gate shells return `Option<R>` already, so an empty
   out-slot there is just `None`.
6. **No `unsafe`, no second build mode, no `cfg` branch for erasure.**

The cold check and replay stay unchanged by construction, given invariants 1-3. The same closure runs through the
same gate with the same `Site`, owner and order, and the cold path runs the same code. Nothing touches `gui::clock`
or `gui::random`.

## Batch 1 (in this order: work that does not need `element.rs`/`styled.rs` first)

GUI-INTRINSIC claims `crates/gui/src/element.rs`, `styled.rs` and `style.rs`. FRAME-SLOT claims, among others,
`crates/gui/src/value/rebind_panic_tests.rs`, `component/control/tests.rs`, `gui/tests/seeded.rs`,
`gui/tests/restyle.rs`, `gui/tests/sources.rs`, `gui/tests/dispatch_turn.rs`, `gui-pbt/tests/keyed_each.rs`,
`tools/measures.txt` and `docs/api/gui.txt`. Do not edit claimed paths. Put new tests in new files, and ask the EM
for `docs/api/gui.txt` when the API snapshot changes (the `into_setting` signature is `#[doc(hidden)]`; check
whether it appears in the snapshot).

### 1a. Engine-local access chain (23.0%). SUPERSEDED by D269: see "Revision D269" at the end

The text below is what round 1 built and measured. Do not build it again.

- `crates/gui/src/engine.rs` (`Held::read` `:364,:372`; `EngineKey::with`/`with_arena`/`access` `:615-636`;
  `try_with`/`try_with_arena`/`try_access`; `allocating` `:3537`; `lend` `:3663`).
  - Add `fn access_dyn(&'static self, check: bool, f: &mut dyn FnMut(&T))`, generic over `T` only, holding today's
    `access` body (stand-in, `held`, `registered`, `Held::read`). Do the same for `try_access_dyn`.
  - `access`/`try_access` become out-slot shells. `Held::read` takes `&mut dyn FnMut(&T)`.
  - Leave `gui_tls::with` (`crates/gui-tls/src/lib.rs:154`) as it is. It becomes per-`T` because its only callers
    are now per-`T`. Do not touch gui-tls unless the re-measure shows it.
- `crates/gui/src/reactive/runtime.rs` (`with` `:624`, `try_with` `:631`, `outside_body` `:2467`,
  `bind_getter` `:2474`). `with` is one shell: `no_forked_read`, then `RUNTIME.access_dyn(false, &mut |rt| ..
  f(&mut rt.borrow_mut()) ..)` with the out-slot. There is no shell inside a shell. `outside_body`'s inner read
  becomes a non-generic `fn in_body() -> bool` (form G).
- `crates/gui/src/component.rs` `with_tree` `:983`: out-slot shell over a non-generic inner.
- Form G at every generic caller in these files: replace `lend(|| f(x))`, `allocating(|| ..)` and
  `bind_getter(|| ..)` with the guard, wherever the enclosing fn is generic over a closure.

### 1b. Bound style values (11.0%)

- `crates/gui/src/value.rs` (`into_setting` impls `:74-185`, `setting` `:91`, `BoundWrite` `:988-1022`, `Mount`
  `:1025-1094`, `Bindings::fixed` `:1337`, `set` `:1414`) and `crates/gui/src/value/source.rs` (`Closure`
  `:467-476`, `watch` `:1109`).
  - `Pair<R, W>` with `R: Read` (closures through `Closure<F>`, and the source kinds) implements `Bound` and a
    `T`-generic `BoundOf<T>` with the one-liners above. `Mount<T>` holds `Rc<dyn BoundOf<T>>`, `last: Option<T>`,
    `wait`, and owns `eval`/`write`/`snapshot`/`prepare`/`due`/`tracked`/`is`/`rebind`.
  - `resolve` gives a `T`-generic `CapturedValue`.
  - `set<T, M, W>` becomes a shell: `Fixed(v) => set_fixed::<T, W>(..)` (per setter, not per caller) and
    `Bound(def) => set_bound(..)`, which is non-generic.
- No edit to `styled.rs` or `element.rs` is needed. The `props!` setters already pass a fn item `W`, and the three
  `element.rs` `set` callers keep their closures, which become `W`. If a change there is needed after all, it waits
  for GUI-INTRINSIC.

### 1c. Gate fns, outside `element.rs` (most of the 6.7%)

- `crates/gui/src/engine/turn.rs`: `Kept::call` `:541`, `call_out`/`call_out_of` `:560,:568`, `reach`/`reach_owned`
  `:587,:591`, `reached` `:605`, `in_turn` `:133`, `thread_turn` `:143`, `dispatch` `:180`, `attempt` `:792`,
  `contained`.
  - One non-generic `reach_erased(site, owner, &mut dyn FnMut())` holds `forking`/`hold`, the debug
    `outside_body`, `field::context`, the lend, `in_turn`/`reached`.
  - The generic fns become out-slot shells that return `Option<R>`, so no fault is needed.
  - `attempt`/`contained` use their own erased cores. `dispatch` reuses `dispatch_erased`.
- `crates/gui/src/engine.rs` `lend` `:3663`: keep it, and use the `UserCode::enter()` guard in generic code
  (form G).

### 1d. Handler edge (after GUI-INTRINSIC releases `element.rs`)

- `crates/gui/src/element.rs`: `in_owner` `:142`, `Node::owned`/`answered` `:2600-2619`, `Div::on_*` `:2624ff`,
  `SpanActs::on_click`/`on_hover`/`on_pointer_move`/.. `:976-1013`.
  - `in_owner<E, R>` takes no `F`. The shell builds `Rc::new(move |e| gate_call::<E, R>(&kept, owner, &fork, &f,
    e))`, one closure per `F` with a body of one call.
  - `SpanActs` makes its `Rc<dyn Fn(..)>` from `f` (the allocation it makes today) and calls a non-generic
    `on_click_rc`, whose listener closure is then one type.

**Batch 1 acceptance:**
- The mono-stats size estimate is **≤ 29.0M** (−30%) and instantiations are **≤ 2.0M**, measured with the phase-1
  mono-stats command. The before and after go in the measure doc. If it drops less than 15%, stop and return to
  the architect (D262).
- `score.py --measure` shows no REGRESS, and the counts are identical per invariant 2.
- The touched scenarios and the new tests pass plain and with `GUI_COLD_CHECK=1`.
- performance-dx-lead has signed the read bench (below) before 1a is committed.

## Batch 2

### 2a. Reactive reads and constructors (8.5%)

- `crates/gui/src/reactive/signal.rs` (`with` `:234`, `with_untracked` `:248`, `update` `:349`, and `set`/`get`
  where generic), `computed.rs` (`new` `:71`, `fresh`, `with` `:148`, `with_untracked`, `with_borrow` `:172`),
  `effect.rs` (`Effect::new` `:24`, `watch` `:98`, `:128`, `:145`), `reactive/mod.rs` (`untracked` `:135`,
  `run_owned` `:174`), `selector.rs`, `collection.rs`, `scope.rs`, wherever their bodies are generic over `F`.
- Reads use a `T`-generic prologue that returns the guards and the borrow (`read_slot`, `link(id, site)`,
  `borrowed(&cell)`). The shell enters the lend guard and calls `f(v)` directly, so a signal read gets **no**
  `dyn` call.
- Constructors: a `T`-generic `alloc_node(created_at)` and `install(id, update)`. Between them the shell builds the
  one `Update` closure it builds today, with a body of one call `update_step::<T>(id, created_at, &f)`. This keeps
  one allocation and adds one indirect call per recompute.

### 2b. Keyed `Rows<T, K>` (5.1%). Recommended as its own engine-lane task, GUI-MONO-ROWS (the EM decides)

- `crates/gui/src/component/control.rs` (`Desc` `:336`, `Kept` `:379`, `Rows` `:410-1220`, `occurrences`
  `:1220`, `mount_row` `:1321`, `show` `:219`, `dynamic_view` `:248`).
- Shape, after Leptos's keyed diff (`references/leptos/tachys/src/view/keyed.rs:512` is generic over `K` only and
  yields an index `Diff`, `:622-678`; `apply_diff` takes the view as `&dyn Fn`):
  - The commit, cold, placement, `end_exits`, exits and referee algorithms run non-generically over row
    identities and an index mapping (`start`, `old_end`, `new_end`, `from: Vec<usize>`, as `commit` builds today at
    `:800-840`).
  - A per-`(T, K)` store (`Box<dyn RowStore>`) does key matching and occurrences (one call per commit), item writes
    (one call per commit with the list of `(row, j)`), mounts (one call per mounted row) and key text for reports.
  - There is at most one `dyn` call per commit plus one per mounted row, and none per kept row in the prefix or
    suffix scan.
  - The referee keeps its own cold mapping in the store, separate from the one the commit uses (failure class 11).
  - Per-`(T, K)` code target: ≤ 150 statements, against about 1,300 today.
- Risk: the typed columns and the non-generic rows must be permuted together. Prefer keying typed data by row
  instance `Id` over parallel vectors.

**Batch 2 acceptance:**
- Size **≤ 24.9M** (−40%) and instantiations **≤ 1.7M**.
- chatcn debug rlib **≤ 2.0 GB** (3.20 GB before).
- Measure counts are identical. The `keyed_each` generator and the 2a scenarios are green plain and cold.

## Failure-class tests first ([failure classes](../failure-classes.md))

These tests pin behaviour that the erasure must keep. Each must be shown to **catch a deliberately broken variant**
of the erasure before the real change lands (AGENTS.md, independent referees). Put each broken variant behind a
test-only switch or a local edit that you revert, and record in the PR note that the test went red.

| Class | Test (new file, e.g. `crates/gui/tests/mono_erasure.rs`, or `#[cfg(test)]` modules beside the code) | Broken variant it must catch |
|---|---|---|
| 1 Panic part-way | A closure panics inside `runtime::with`/`EngineKey::with` thunks: the runtime borrow is released, the out-slot is never read, the next access works. A click handler panics through `gate_call`: the answer is the default or fork answer, the panic reaches the arbiter, and later handlers in the same dispatch run. A bound closure panics in `Pair::get` during `eval`: the node keeps its last style (the class `rebind_panic_tests.rs` covers; extend it after FRAME-SLOT releases, or add a sibling file). `Computed` `update_step` panics. | The thunk stores `out` before calling `f`; the gate shell drops the panic; `Mount::eval` sets `last` before `get` returns. |
| 2 Re-entry | A thunk calls `runtime::with` again, and `EngineKey::with` on another key and on the same key. A handler writes a signal and dispatches inside the gate. `Signal::update`'s closure reads the same signal and gets the same misuse fault text as today. | The shell holds the `RefMut` across the user closure; the misuse message is lost. |
| 3 Disposal mid-flight | A handler disposes its own owner while it runs through `gate_call`. A computed is disposed during its recompute. A bound closure's node is unmounted during `eval`. | `gate_call` reads `owner` after the call; `install` runs after a dispose. |
| 6 Repeated and mixed setters | A node rebuilt with the same setter given a closure, then a value, then another closure, then the first closure type again: reuse and remount as today, with `alloc` identical. A generic helper passes the **same closure type** to two setters of the same `T` (`bg` and `border_color`): no cell reuse across setters. | `rebind` keyed on `T` only (invariant 3). |
| 19 Late call into a disposed owner | A stray handler call after the owner is disposed runs nothing and answers the default. | `gate_call` skips `Kept::owned`'s hold check. |
| 8, 11 (2b only) | Keyed rows keep identity across moves, duplicates and revival; the referee catches a commit that misplaces one row. | The store's commit mapping is reused as the referee's mapping (it must then miss a seeded misplacement). |

## Generators to extend (before asking for review)

- **Reactive:** `crates/gui-pbt/tests/reactive_graph.rs`. Add ops that read and write through every erased entry
  (`with`, `with_untracked`, `update`, `Computed::with`/`get`/`with_untracked`, `Effect`, `watch`, `untracked`),
  including panicking and re-entrant closures, judged against the recompute-everything model.
- **Dispatch:** `crates/gui/tests/dispatch_kinds.rs`. Its fault injection must cover each kind of user code that now
  goes through `reach_erased`/`gate_call` (handler, callback, timer, effect, cleanup).
- **Bound setters:** a new seeded generator `crates/gui/tests/bound_setters_seeded.rs`, because `seeded.rs` and
  `restyle.rs` are claimed by FRAME-SLOT. It gives random setters a value, a closure or a source, rebuilds and
  toggles signals, and checks every step with `check_cold`. It also counts mount reuse per `(closure type, setter)`
  against a model of invariant 3.
- **Structure (2b):** `crates/gui-pbt/tests/keyed_each.rs`, after FRAME-SLOT releases it.

## Bench for performance-dx-lead to sign (before 1a is committed)

The extra indirect call per engine-local access (1a: every `runtime::with`, so on every signal read, write and
track) and per gated user-code call (1c/1d).

- A new release harness `crates/gui/tests/mono_cost.rs` (`#[ignore]`), printing `MONO_COST-MEASURE` lines with
  instructions:
  - 10^6 `Signal::with` reads in one effect;
  - 10^5 `Computed` recomputes over a chain of 10;
  - 10^4 click dispatches through a 3-handler bubble;
  - one rebuild of 1,000 nodes with 5 bound setters each.
- Take it before and after on a quiet machine (load below the CPU count), release build.
- Also run `crates/shadcn/bench.sh --prev` on a read-heavy page (data table), a chart page and the virtual-list
  page: `best_instructions` and p50 within the bench's noise.
- Proposed budget: ≤ +3% instructions on the read case, ≤ +1% on the bench pages. If 1a misses it, put `#[inline]`
  on `access_dyn`, which stays per-`T` in debug, and measure again. If that also misses, drop 1a and keep form G
  only (D264 revisit clause).

## Out of scope here

- The `check.sh` generic-edge scan, the `score.py` mono-stats ratchet, the AGENTS.md line and the review-skill item
  are phase 5 (brief), after this lands.
- Thinning in primitives and shadcn: their direct share is 0.15%.
- File anything else you find with `guard.py issue`.

## Budget (performance-dx-lead, D265)

D265 is canonical; it supersedes the "Proposed budget" line of the bench section above.

- **Compile.** Use the phase-1 mono-stats command, and take before and after on the same tree.
  - Batch 1: size ≤ 0.70× before (≤ 29.0M while chatcn is unchanged from the 41.5M tree), and instantiations
    ≤ 2.0M.
  - Batch 2: size ≤ 0.60× (≤ 24.9M), instantiations ≤ 1.7M, and a chatcn debug rlib from your own build
    ≤ 2.0 GB.
  - Check time after one edit: record it. It has no target, because a check runs no mono collection.
- **Runtime gate.** Write `crates/gui/tests/mono_cost.rs` (`#[ignore]`, release).
  - It prints `MONO_COST-MEASURE <case>: setups .. unmounts .. bindings .. alloc .. frame_alloc .. bytes .. instr ..`
    for the cases `read`, `recompute`, `dispatch` and `rebuild`, as in the bench section above.
  - Add it to `tools/measures.txt`. That file is claimed by FRAME-SLOT, so ask the EM.
  - `instr` is the minimum of 5 rounds after one warm-up round, all in one process (`gui::instructions`). Run on a
    quiet machine (1-minute load < 10) with `--release --locked`.
  - Pass, compared with before on the same tree:
    - every case's `instr` ≤ +3.0%;
    - `setups`, `unmounts`, `bindings`, `alloc` and `frame_alloc` identical;
    - `bytes` moves only by pointer width.
  - Run the gate after 1a, after 1c/1d and after 2a.
- **Bench pages.** Run `crates/shadcn/bench.sh --prev table chart message-scroller` and record before and after in
  the measure doc.
  - It blocks only on SLOWER or on more allocations.
  - +1% is below the bench's 8% instruction noise, so it is not a gate.
  - Wall time is not gated (D114).
- **Fallback.** If `read` is over +3%, put `#[inline]` on `access_dyn` and measure again. If it is still over, drop
  1a and keep form G. The architect then re-sets the batch-1 size target; runtime is never traded for build time.
- **2b.** Accepted: one `dyn` call per commit plus one per mounted row, and zero per kept row.
  - Add a harness at n = 10,000 keyed rows with the cases unchanged recommit, append 1, move 1, remove 1 and
    reverse.
  - Its line adds `store_calls`, a test-only count, which must equal 1 + the rows mounted in that commit.
  - `setups`, `unmounts`, `bindings` and `alloc` stay identical, and `instr` ≤ +3% per case.

## Round 1 status (1a)

- 1a is implemented, and the runtime gate fails: read +37.7% with the `#[inline]` fallback. The numbers are in
  [measure](measure-gui-mono.md) "Batch 1a". It waits for the architect (D264 revisit clause).
- Line for `tools/measures.txt` (the EM routes it):
  `SHADCN_RS_AGENT=GUI-MONO cargo test -q --release --locked -p gui --test mono_cost -- --ignored --nocapture --test-threads=1`

## Round 2 status (1a-prime, D269)

- Steps 1-3 done. Size -18.0%, instantiations -16.0%. MONO_COST within +3.0% on every case. Numbers in
  [measure](measure-gui-mono.md) "Batch 1a-prime". Next: 1b, 1c, then 1d.

## Status (1b and 1c, task GUI-MONO-1B)

- Done. Size -14.3% on the 1a-prime tree (29.19M, 0.703x of phase 1), instantiations 2.04M. MONO_COST within
  +0.5% on every case, counts identical, rebuild `bytes` +8 per mount (fat pointer). Numbers in
  [measure](measure-gui-mono.md) "Batches 1b and 1c". Batch 1 needs 1d for its 29.0M / 2.0M target.
- `reactive::runtime::bind_getter` is `#[cfg(test)]` now; the engine enters `BindGetting` as a guard.
- Not in 1c: `Here::run`/`run_in` and `Stored::run`/`call`/`call_once`/`run_once` stay generic over their
  closures (they call the erased gate through `reach`).

## Status (2a, task GUI-MONO-2A)

- Done for `Signal`, `Computed`, `Effect::new`, `watch` and `run_owned`. Size -10.5% on the 1b/1c tree (26.13M,
  0.629x of phase 1), instantiations 1.83M. MONO_COST read +1.42%, recompute +1.56%, the others under +0.3%;
  counts identical. Numbers in [measure](measure-gui-mono.md) "Batch 2a".
- A recompute's store step is a direct per-`T` call (`Computed::store`), not `update_step(&f)`: the closure calls
  `f()` and passes the value, so no indirect call was added.
- Not in 2a: `selector.rs`, `collection.rs` and `scope.rs` had no closure-per-`f` left on the access chain.

## Status (1d, task GUI-MONO-1D)

- Done: `in_owner` is one closure per handler over a per-`(E, R)` `Gate::call` taking `&dyn Fn`, `SpanActs::on_*`
  go through non-generic `on_*_rc`, and `reached` calls the lend directly (issue 733: one `dyn` thunk call per
  gated call). Size -1.6% on the 2a tree (25.72M, 0.620x of phase 1), instantiations 1.79M (0.628x); chatcn
  debug rlib 2.35 GB. MONO_COST dispatch +0.14%, the rest within ±0.15%; counts identical. Numbers in
  [measure](measure-gui-mono.md) "Batch 1d". Batch 1 is complete; batch 2's size, instantiation and rlib targets
  need 2b.

## Status (2b, task GUI-MONO-ROWS)

- Done: `Rows<T, K>` keeps the typed records, diff, writes, mount, cold listing and the referee's listing; a
  non-generic `Core` does the teardown, exits, revival, order and every referee check. No `dyn` per commit or per
  mounted row (better than D265's allowance); `store_calls` = 1 + mounts in every 10k case. MONO_COST rows cases
  +0.4% to +1.6% on the same tree, the rest flat, counts identical. Issues 738 and 742 folded. Numbers in
  [measure](measure-gui-mono.md) "Batch 2b".
- Size -31.2% on the 1d tree (17.69M, 0.426x of phase 1), instantiations 1.33M (0.468x), chatcn debug rlib
  1.72 GB: batch 2's targets (<= 24.9M, <= 1.7M, <= 2.0 GB) are met.
- r2: The record teardown is generic again, so each key drops right after its own `finish_row` in reverse,
  as HEAD did. Removal bytes equal HEAD's (740,625 for 1,024 rows). `store_calls` is counted at the dyn call
  sites, and a per-kept-row view call is caught. A class 8 test covers revival inside the list. `control`
  grows by +95k of mono size. Details in [measure](measure-gui-mono.md) "Round 2".

## Status (phase 5 guardrails, task GUI-MONO-GUARD)

- **Generic-edge scan** `tools/edgescan` (standalone `syn` bin with its own `[workspace]` and lock, so no library
  crate gains a dependency; syn 2.0.119 is the version the workspace lock already has). `tools/check.sh` runs it
  when gui, gui-tls, primitives, shadcn or `tools/edgescan/` changed, and the fixture tests when `tools/edgescan/`
  changed. It walks each crate's module tree from `lib.rs` and checks every fn at every visibility, fns nested in
  bodies included, that has a type parameter (its own or its impl's or trait's) bounded by `Fn`/`FnMut`/`FnOnce`/
  `IntoElement`/`IntoValue`/`ScopeBody`/`ListRows`/`View`, inline or in any where clause of the impl or the
  method, or an `impl <that>` argument. An item is skipped only when its `cfg` requires `test` (parsed: `test`,
  `all(test, ..)`; never under `not(..)` or an `any(..)` with a non-test arm). A `cfg_attr(.., path = ..)` module
  is read from every branch whose file exists; a missing conditional file is a printed warning, a missing
  unconditional one an error. `fat`: more than 8 statements or 40 expression nodes. `closure`: a closure literal or
  a `let` bound to one passed by value, such a `let` or the fn's own closure parameter passed by reference, or any of
  these inside a tuple or a constructor (`g(Some(|| ..))`), handed to a call other than `Box/Rc/Arc::new`, a
  constructor called directly (`Wrapper(|| ..)`, legitimate erasure) or a std adapter method (`map`, `filter`,
  `for_each`, `unwrap_or_else` and the rest of `STD_ADAPTERS`). `let` bindings are scoped, so a later non-closure
  `let` shadows. `&mut |..|` written in place reaches a `dyn` parameter and passes.
- **Keys** name the impl: `<Type<T> as Trait>::f`, `Type<T>::f`, `Trait::f`, a free fn, or `outer::inner`, prefixed
  by the inline modules the item sits in (`a::<super::Holder<F> as Read>::read`), so one keep row cannot exempt two
  impls, even of two same-named traits in sibling modules.
- **Round 3:** a closure literal borrowed in place (`g(&|| ..)`, `g(&mut || ..)`) is flagged like a bare one.
  Syntax cannot tell a `&mut dyn FnMut` callee (the erased out-slot thunk) from a `&mut impl FnMut` one, so erased
  sites take a keep row whose reason starts "callee takes &mut dyn" (or "&dyn"): 7 added (`turn`, `in_turn`,
  `dispatch_own`, `call_out_of`, `reach_owned`, `Here::run` in `engine/turn.rs`; `ExtentTree::reorder`). Debt is
  unchanged at 623.
- **Allowlist** `tools/edgescan/allow.tsv`: 65 keep rows (58 in round 2, 7 "callee takes &mut dyn" in round 3) with a reason (the D269 access chain: `gui_tls::with`
  and kin, `EngineKey<T>::access` and kin, `LogKey<RefCell<L>>::*`, `runtime::with`/`try_with`,
  `component::with_tree`; form D `in_owner`, whose `&f` reaches `Gate::call`'s `&dyn Fn`; form P setters whose
  closure coerces to `Node::attr`'s `fn(&mut Attrs, T)` or is `value::set`'s `W`), and 157 per-file `debt=N`
  rows holding the 623 findings that were in the tree when the scan landed (issue 755). Round 2 lowered 45
  ceilings (std adapters and shadowing no longer count) and added 4 sites the stricter rules now see:
  `list/view.rs` +1, and `motion/referee.rs`, `testing.rs`, `testing/motion_check.rs` (behind
  `cfg(any(test, feature = "testing"))`, hidden before). A debt count is a ceiling: more fails, fewer prints
  `LOWER` for the task that erased them. A keep row that matches nothing fails as stale.
- **Proof:** `tools/edgescan/tests/fixtures.rs` (12 tests; round 3 adds `r3miss/`: `&|| ..`, `&mut || ..` and
  a `&mut dyn` thunk flagged, two `Read` traits in sibling modules keyed apart; both run red first, then green). `shell/` (accepted shapes) and `r2clean/` (round 1
  false positives: shadowing, std adapters, tuple-struct store, `&mut || ..` thunk, test-only cfg) give no finding.
  `broken/` (a fat generic handler, a closure handed from an `F: FnOnce` fn to a generic `engine::with`, a
  `let`-bound closure in an `E: IntoElement` fn) gives exactly those three violations. `r2miss/` (round 1 misses:
  production code under `cfg(not(any(test, ..)))` and `cfg(any(test, debug_assertions))`, a method-level
  `where F: Fn` on the impl's `F`, `g(&f)`, `g(&mut f)`, `g(&let_closure)`, `g(Some(|| ..))`, `g((1, || ..))`, a
  generic fn nested in a body, two trait impls with one method name) is all flagged with distinct keys. `cfgattr/`
  scans the existing `cfg_attr` branch, warns on the missing one, and errors on a missing unconditional module.
  Each round-2 test was run red on the round-1 scanner first (7 of 7 failed), then green.
- **Blind spots** (the scan is syntactic): macro bodies and calls wrapped in a macro (`props!`, a `macro_rules!`
  that defines fns); a closure stored in a struct field and passed later; a closure returned from a helper and then
  passed; a by-reference or by-value pass the scan cannot type (a `&f` to a `&dyn` parameter is reported, a keep
  row covers it); an edge trait not in `EDGE_TRAITS` (extend the list when a trait gains a blanket impl over
  `F: Fn*` or takes an element). The backstop for all of them is the `score.py` mono-stats ratchet below, which
  counts instantiations directly.
- AGENTS.md "Engineering invariants" line and the review skill's "Look for" item are in.

## Pending for score.py/measures.txt

GUI-MONO-SCORE implemented both `MONO_COST` commands, the `mounts` and `store_calls` regression checks,
and opt-in `--mono` collection and ratchets. The scoreboard's R6 detail includes `mono_amp`.
`python3 tools/score.py --test-mono` exercises the parser, ratchets, baseline lookup, and cargo lifecycle with
fixtures. `tools/check.sh` does not invoke `--mono`. The first successful `--mono --write` at GATE, K8, or
RELEASE establishes the baseline.

The filtered release run parsed all 10 cases with zero regressions and zero failed commands after accounting
for libtest's progress dots. It captured measure rows in memory to avoid changing the shared ledger.
The full chatcn mono-stats build was skipped because the one-minute load exceeded 6.

Round 2 makes `--write` preserve the scoreboard baseline on any RATCHET or REGRESS. Mono collection
signals the cargo process group and waits for cargo on every exit, including when cargo has already exited.
The fixtures cover a repeated 100 → 104 regression and cleanup after ready stats, a build error, an
exception, and an interrupt.

### measures.txt (`MONO_COST`, `rows_*`)

Append these two lines (the harness `crates/gui/tests/mono_cost.rs` is all `#[ignore]`, release; split so a
rows regression names its own command):

```
cargo test -q --release --locked -p gui --test mono_cost -- --ignored --nocapture --test-threads=1 --skip rows_
cargo test -q --release --locked -p gui --test mono_cost rows_ -- --ignored --nocapture --test-threads=1
```

They print `MONO_COST-MEASURE <case>: setups .. unmounts .. bindings .. alloc .. frame_alloc .. bytes .. instr ..`
for `read`, `recompute`, `dispatch`, `write`, `rebuild`, plus `mounts .. store_calls ..` for `rows_same`,
`rows_append`, `rows_move`, `rows_remove`, `rows_reverse`. With today's score.py, setups/unmounts/bindings are
EXACT (rise = REGRESS), alloc/frame_alloc/bytes +20% WARN, `instr` recorded only (D114). Add to score.py, next to
`FRAME_EXACT`:

```python
MONO_EXACT = ("mounts", "store_calls")  # GUI-MONO-ROWS: store_calls = 1 + mounts; a rise is per-row dyn work
...
exact = (k in EXACT or (m.group(1) == "FRAME" and k in FRAME_EXACT)
         or (m.group(1) == "MONO_COST" and k in MONO_EXACT))
```

D265's `instr` <= +3.0% per case stays a task gate the engineer runs (min of 5, quiet machine), not a score.py
ratchet, until RELEASE makes timings gating (D114).

### score.py mono-stats ratchet (`--mono`; GATE, K8 and RELEASE rows only)

It needs a chatcn debug build (about 5 min to the stats, about 5 GB of swap at peak on the 16 GB machine), so it
runs only with `--mono`, which the owner passes with `--write` at GATE, K8 and RELEASE; never in `check.sh`,
never in a task's own run.

- Command (the phase-1 command, writing into the agent's target dir, never into the repo):
  `RUSTC_BOOTSTRAP=1 cargo rustc -q --locked -p chatcn --lib --features gallery -- -Zdump-mono-stats=$T/mono-stats -Zdump-mono-stats-format=json`
  with `T=$(tools/bin/target-dir)`. The stats file `$T/mono-stats/chatcn.mono_items.json` is written when mono
  collection ends, before codegen. score.py deletes any old copy before it starts, then polls every 5 s; a fresh
  mtime alone is not "ready" (rustc may still be writing). It is ready only when the file parses as a complete
  JSON list **and** its size is the same on two polls in a row. Only then does score.py stop the cargo process
  group (codegen adds nothing to the count and is what swaps). If the build ends first, read the file then. If
  the build exits non-zero before the file is ready, the row records `mono_*` empty and prints FAIL, never a
  partial count.
  Never llvm-lines (it swapped the machine, measure doc phase 1).
- Parse: the JSON is a list of `{name, instantiation_count, size_estimate, total_estimate}`. Row keys:
  - `mono_inst` = sum of `instantiation_count`;
  - `mono_size` = sum of `total_estimate`;
  - `mono_own` = sum of `total_estimate` over names that start with `chatcn::` or `<chatcn::` (chatcn's own code);
  - `mono_amp` = `mono_size / mono_own`, two decimals (what one unit of chatcn code costs in instantiated
    generics; it stays comparable while the CHATCN batches keep adding elements).
- Ratchet (in `ratchets()`, against the last row that has the key):
  - `RATCHET mono_amp a -> b` when b > a x 1.03 (3%: mono-stats is deterministic for a given tree, so the
    tolerance only absorbs ordinary code churn; a re-fattened generic edge moves it by more, e.g. 1d alone was
    -1.6% of size and 2b -31%);
  - `RATCHET mono_inst/mono_size a -> b` when b > a x 1.03 **and** `mono_own` rose by less than 1% (chatcn did
    not grow, so the total must not);
  - `WARN mono_size a -> b` above +20% whatever the cause, filed as an issue.
- Baseline: the first row written with `--mono` (expected near the 2b numbers on 948005e4: 1,334,040
  instantiations, 17,694,257 size estimate, plus r2's +95k).
- Readiness: R6 text gains `mono_amp`; no new R criterion.

## Revision D269: 1a is a hot/cold split, not a `dyn` chain

Round 1 erased the chain behind `dyn` (D264 1a). Mono size fell 14.7%, but the release cost rose: read +37.7%,
recompute +48.3%, dispatch +15.2% and rebuild +8.8% (measure doc, "Batch 1a"). The cause: before erasure, every
chain fn had one caller per closure, so LLVM inlined the whole chain. A per-`T` inner has thousands of callers, so
it does not inline and the thunk is not devirtualized. A signal read makes several accesses, so the cost multiplies.

**New rule for per-access and per-read paths.** The generic fn stays generic over the caller's closure, small and
inlinable. It keeps the TLS lookup, the borrow and the call: in release, today's hot path exactly. Everything
debug-only or cold leaves the generic body for a per-`T` or non-generic fn that is out of line. Truly cold paths
get `#[cold] #[inline(never)]`. Prior art:
- std keeps `RefCell::borrow_mut` inline and outlines `panic_already_borrowed` with `#[cold] #[inline(never)]`
  (`library/core/src/cell.rs:911-915`, nightly-2026-09-07). `LocalKey` outlines `panic_access_error` the same way
  (`library/std/src/thread/local.rs:381-384`).
- hashbrown keeps `reserve` inline and outlines `#[cold] #[inline(never)] reserve_rehash`; its comment says
  `unwrap_or_else` "bloats LLVM IR" (`hashbrown-0.16.1/src/raw/mod.rs:954-958`, `:997-999`).
- GPUI uses `dyn` only at once-per-event depth: `listener` is `#[inline(always)]` and `invoke_listener` is
  `#[inline(never)]` over `&dyn` (`references/zed/crates/gpui/src/app/context.rs:240-251`, `:931-938`).

Form D (`dyn` with an out-slot) stays where the call happens once per user-code call (the gate, a handler). It is
never allowed on a per-access or per-read path.

### 1a-prime, step 1: rework the tree, do not wholly revert it (Edit only; no `git restore`)

Use `git diff` of the four files as the reference.
- **Restore** the generic `FnOnce` chain as it was before 1a:
  - `Held::read`;
  - `EngineKey::with`/`with_arena`/`access`, `try_with`/`try_with_arena`/`try_access` and `with_borrow_mut`;
  - `runtime::with`/`try_with`;
  - `component::with_tree`.
- **Delete** `access_dyn`, `try_access_dyn` and `unanswered`.
- **Keep** the form-G guard conversions, which have no runtime cost: `Allocating::enter`, `BindGetting`,
  `UserCode::enter` in `bind_getter`/`component.rs`, `in_body()`, `owned_by_scope`. Also keep the `mono_cost`
  harness and the new tests.

### 1a-prime, step 2: the hot/cold split of the chain

- `crates/gui/src/engine.rs`:
  - `Held::read` (debug) becomes `f(&self.value())`, where `fn value(&self) -> Ref<'_, T>` is per-`T` and calls a
    non-generic `#[cold] #[inline(never)] fn unset(name: &'static str) -> !` with the same message and the same
    `#[expect]`. In release, `read` stays `f(&self.value)`.
  - `access`/`try_access` become `gui_tls::with(.., |slot| { let h = self.resolve(slot, check); h.read(f) })`.
    `resolve` is per-`T`: in debug it is out of line and does `stand_in`, `held` and `registered`; in release it
    is `#[inline]` and is `held` only, as today.
  - `held`: its first-touch init (`get_or_init` with `initing`/`made_by`) and the capacity fault move to
    `#[cold] #[inline(never)]` per-`T`/non-generic fns. The found-slot path (`get` + `downcast_ref`) stays inline.
- `crates/gui-tls/src/lib.rs` `with`/`try_with` `:154-164`: the slot lookup
  `s.get_or_init(new_slots).get(index)` moves to a non-generic `#[inline] fn slot_at(..) -> Option<&Slot>`, so
  each closure is one call.
- `crates/gui/src/reactive/runtime.rs`: `with` stays one generic closure over `with_arena`, with no extra level.
  The debug-only `no_forked_read` is already a non-generic call.

### 1a-prime, step 3: cut the instance count at the source (2a's prologue hoisting, moved forward)

No closure handed to `runtime::with`, `EngineKey::with`, `allocating` or `with_tree` may be defined inside a fn
that is generic over a caller's closure. Each such block moves to a per-`T` or non-generic helper:
- Debug-only blocks go out of line, for example `Signal::with`'s `rt.capture(self.id, site)` (`signal.rs:234-244`)
  and `call_out_of`'s debug `outside_body`.
- Release blocks become an `#[inline]` helper, for example `Computed::with`'s `track` + `capture` as
  `fn link(&self, site)` (`computed.rs:148-163`).

Files: `reactive/signal.rs`, `computed.rs`, `effect.rs`, `reactive/mod.rs`, `selector.rs`, `collection.rs`,
`engine/turn.rs`. None is claimed by another task today. The rest of 2a (the constructors' `update_step`) stays
in batch 2.

### Expected, and gates

- **Estimate** from the measure doc's per-instance rows 1-12. The chain is about 167 MIR statements per closure.
  - The split leaves about 106. std's `LocalKey::with`/`try_with` (37) stay per closure.
  - That is about −3.4M (−8%), against 1a's −6.1M (−14.7%): about 55% of 1a's chain gain, at zero release cost
    on the debug-only and cold parts.
  - Step 3 should cut `runtime::with`'s 47,310 instances by an estimated third to half (the `Computed::with` 11.3k
    and `with_borrow` 12.0k rows, and the `Signal` reads): about another −1.5M to −3M.
  - New 1a: about −10% to −15% of size.
- **Runtime gate:** D265 unchanged. Every `MONO_COST` case is ≤ +3.0% against the pre-1a tree, and the counts are
  identical. The release hot path is meant to be today's code. If a case is over, the hoisted helper that caused
  it gets `#[inline]` or moves back, and its share is given up.
- **Batches 1b, 1c, 1d and 2 stand** as D264 describes. Each is gated by its `MONO_COST` case: rebuild for 1b
  (`Mount<T>` → `dyn BoundOf<T>` adds one call per eval), dispatch for 1c/1d (one thunk call per user-code call),
  recompute for 2a. A site that fails its case takes this hot/cold split instead of `dyn`.
- **Batch-1 size target (D265: ≤ 29.0M).** Expected total: 1a-prime −10 to −15%, 1b about −9%, 1c/1d about −5%,
  so about −24% to −29%. It may fall short. If it does, performance-dx-lead and the architect re-set the target.
  `dyn` is not added on read paths to reach it.

### Round 2 order

1. Step 1, the rework.
2. Step 2, the split. Run `MONO_COST` and mono-stats and record both in the measure doc.
3. Step 3, the hoisting. Run `MONO_COST` and mono-stats again and record them.
4. 1b, 1c, then 1d once GUI-INTRINSIC releases `element.rs`.
