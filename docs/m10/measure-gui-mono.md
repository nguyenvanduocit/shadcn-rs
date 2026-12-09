# GUI-MONO phase 1: where chatcn's build cost comes from

Task GUI-MONO, decision D262, brief [brief-gui-mono.md](brief-gui-mono.md). Measured 2026-12-09 on the tree as it
stood then (master e56d1205 plus other agents' uncommitted chatcn and gui edits). The machine is 10 cores and 16 GB.
Other engine builds were running, with load 4 to 6.

## Commands

| What | Command | Result |
|---|---|---|
| LLVM lines (as briefed) | `SHADCN_RS_AGENT=GUI-MONO cargo llvm-lines -p chatcn --lib --features gallery` | **PENDING.** It was killed twice in chatcn's rustc: first by a session restart, then by the supervisor after 23 min. The box was at 7.1 of 8 GB swap, and rustc was in U state with about 10 CPU-min done. Text IR for about 2.85M mono items does not fit beside the other builds. |
| Mono stats (used instead) | `SHADCN_RS_AGENT=GUI-MONO RUSTC_BOOTSTRAP=1 cargo rustc -p chatcn --lib --features gallery -- -Zdump-mono-stats=docs/m10/gui-mono-stats -Zdump-mono-stats-format=json` | `docs/m10/gui-mono-stats/chatcn.mono_items.json` (13 MB, raw data, do not commit). It was written about 5 min after start. I then stopped the build's codegen myself, because swap had climbed to 5.9 GB. |
| rlib size | `ls -l` of the newest debug chatcn rlib on the build volume | My own build did not reach the rlib (see above), so I read CHATCN-VERIFY's build of 2026-12-08 23:21: `libchatcn-ecaf8fcc37089cfd.rlib` = **3,200,532,232 bytes (3.20 GB)**. Builds from 2026-12-07 were 3.03 GB. |
| Check after one edit | `touch crates/chatcn/src/lib.rs; time SHADCN_RS_AGENT=GUI-MONO cargo check -p chatcn --lib --features gallery` | **0.29 s wall.** Forge served the unit from its content store, because a touch does not change content. Forge reports the chatcn check unit as **23.8 s of rustc**, which is the check time after a real content edit. The warm first check took 46.6 s wall. A check runs no mono collection and no codegen, so the 7 CPU-min per edit is codegen: a `cargo build`/`test` does it and a check does not. |

The `--features gallery` flag matches what the tests build: the dev-dependency enables it.

## Totals (rustc mono stats; the size estimate is rustc's MIR-statement count, a proxy for LLVM lines)

- **94,366** distinct mono items and **2,851,775** instantiations (D236 estimated about 2.1M closure monomorphizations).
  690,756 of the instantiations are closures.
- **Total size estimate: 41,516,807**. LLVM lines are PENDING (see above). LLVM lines scale with this estimate
  for the same code, so the shares below carry over.
- Share by the crate that defines the item:

  | gui | std | core | hashbrown | gui_tls | alloc | chatcn's own modules | shadcn | primitives |
  |---|---|---|---|---|---|---|---|---|
  | 46.6% | 33.9% | 5.3% | 4.1% | 4.1% | 0.5% | about 3–4% | 0.1% | 0.04% |

  chatcn's own code is about 4% of what chatcn compiles. The rest is generic code instantiated per chatcn type, and
  almost all of it is gui generics: std's `LocalKey`, `Rc`, `Box` and `catch_unwind` rows have the same counts as the
  gui rows that call them.

## Top 40 items by size × instantiations (51.7% of the total)

| # | total est. | share | instances | size | item |
|---|---|---|---|---|---|
| 1 | 1,752,957 | 4.22% | 56,547 | 31 | `gui::engine::Held::<T>::read` |
| 2 | 1,696,410 | 4.09% | 56,547 | 30 | `std::thread::LocalKey::<T>::try_with` |
| 3 | 1,639,805 | 3.95% | 56,545 | 29 | `gui::engine::EngineKey::<T>::access::{closure#0}` |
| 4 | 1,049,792 | 2.53% | 22,336 | 47 | `<std::rc::Weak<T, A> as std::ops::Drop>::drop` |
| 5 | 1,036,819 | 2.50% | 14,203 | 73 | `<std::slice::Iter<'a, T> as std::iter::Iterator>::fold` |
| 6 | 1,017,810 | 2.45% | 56,545 | 18 | `gui_tls::with::{closure#0}` |
| 7 | 827,695 | 1.99% | 15,049 | 55 | `gui::value::set` |
| 8 | 756,960 | 1.82% | 47,310 | 16 | `gui::reactive::runtime::with::{closure#0}` |
| 9 | 678,540 | 1.63% | 56,545 | 12 | `gui::engine::EngineKey::<T>::access` |
| 10 | 678,540 | 1.63% | 56,545 | 12 | `gui_tls::with` |
| 11 | 618,516 | 1.49% | 51,543 | 12 | `std::rc::Rc::<T>::new` |
| 12 | 567,720 | 1.37% | 47,310 | 12 | `gui::reactive::runtime::with` |
| 13 | 525,980 | 1.27% | 15,028 | 35 | `<gui::value::Mount<R, W> as gui::value::Mounted>::eval` |
| 14 | 525,980 | 1.27% | 15,028 | 35 | `<gui::value::Mount<R, W> as gui::value::Mounted>::rebind` |
| 15 | 486,605 | 1.17% | 69,515 | 7 | `std::boxed::Box::<T>::new` |
| 16 | 478,120 | 1.15% | 11,953 | 40 | `gui::Computed::<T>::with_borrow` |
| 17 | 423,959 | 1.02% | 18,433 | 23 | `std::rc::Rc::<(dyn std::any::Any + 'static), A>::downcast` |
| 18 | 419,506 | 1.01% | 11,338 | 37 | `gui::Computed::<T>::with` |
| 19 | 419,256 | 1.01% | 34,938 | 12 | `gui::engine::lend` |
| 20 | 404,670 | 0.97% | 615 | 658 | `<gui::component::control::Rows<T, K> as gui::component::control::State>::referee` |
| 21 | 401,652 | 0.97% | 22,314 | 18 | `<std::rc::Rc<T, A> as std::ops::Drop>::drop` |
| 22 | 395,815 | 0.95% | 56,545 | 7 | `std::thread::LocalKey::<T>::with` |
| 23 | 391,824 | 0.94% | 8,163 | 48 | `gui::engine::turn::dispatch` |
| 24 | 380,070 | 0.92% | 615 | 618 | `<gui::component::control::Rows<T, K> as gui::component::control::State>::commit` |
| 25 | 330,616 | 0.80% | 15,028 | 22 | `gui::value::setting` |
| 26 | 321,516 | 0.77% | 2,748 | 117 | `gui::Computed::<T>::new::{closure#1}` |
| 27 | 286,242 | 0.69% | 8,674 | 33 | `<hashbrown::map::HashMap<K, V, S, A> as std::iter::Extend<(K, V)>>::extend` |
| 28 | 281,582 | 0.68% | 20,113 | 14 | `std::panic::catch_unwind` |
| 29 | 281,430 | 0.68% | 18,762 | 15 | `std::rc::RcInnerPtr::inc_strong` |
| 30 | 270,504 | 0.65% | 15,028 | 18 | `gui::value::source::watch` |
| 31 | 245,454 | 0.59% | 22,314 | 11 | `std::rc::Rc::<T, A>::drop_slow` |
| 32 | 240,448 | 0.58% | 15,028 | 16 | `<gui::value::Mount<R, W> as gui::value::Mounted>::write` |
| 33 | 230,178 | 0.55% | 17,706 | 13 | `std::iter::adapters::map::map_fold::{closure#0}` |
| 34 | 212,352 | 0.51% | 15,168 | 14 | `gui::reactive::runtime::bind_getter` |
| 35 | 212,280 | 0.51% | 14,152 | 15 | `gui::engine::allocating` |
| 36 | 211,120 | 0.51% | 2,639 | 80 | `<T as std::slice::<impl [T]>::to_vec_in::ConvertVec>::to_vec` |
| 37 | 200,208 | 0.48% | 1,552 | 129 | `core::slice::sort::stable::quicksort::stable_partition` |
| 38 | 195,008 | 0.47% | 17,728 | 11 | `std::option::Option::<T>::is_some_and` |
| 39 | 193,248 | 0.47% | 5,368 | 36 | `gui::engine::turn::reach_owned` |
| 40 | 186,128 | 0.45% | 23,266 | 8 | `core::bool::<impl bool>::then` |

## Grouped by the gui fn they come from

I grouped items by their def path with `{closure#N}` stripped. Items are then summed into the mechanism that
instantiates them. A std row goes to a group only when its instance count matches that group's chain, for example
`LocalKey::try_with` 56,547 = `Held::read` 56,547.

| Group | Share | Instances | Source fns (file:line) |
|---|---|---|---|
| **A. Engine-local access chain:** each closure handed to an engine-local key instantiates about 10 fns (about 170 statements) | **23.0%** | 56,545 per link | `EngineKey::with` `crates/gui/src/engine.rs:615`, `with_arena` `:622`, `access` `:626` and its closure, `Held::read` `:372`, `gui_tls::with` `crates/gui-tls/src/lib.rs:154`, std `LocalKey::with`/`try_with`. The main entry is `reactive::runtime::with` `crates/gui/src/reactive/runtime.rs:624` (47,310 of the 56,545), plus `engine::allocating` `engine.rs:3537` and `component::with_tree` `component.rs:983`. |
| **B. Bound style values** (`impl IntoValue` given a closure): one `Mount<R, W>` vtable per (closure, setter) pair | **11.0%** | 15,028 | `value::set` `crates/gui/src/value.rs:1414`, `setting` `:91`, `BoundWrite<R,W>` `:988-1022` (resolve, mount, apply), `Mount<R,W>: Mounted` `:1025-1094` (eval, rebind, write, snapshot, is, due, tracked, prepare), `source::watch` `value/source.rs:1109`, `bind_getter` `reactive/runtime.rs:2474`, `Node::attr` `element.rs:2129`, `Styled::*` setters, `text_bound`/`text_spans` `element.rs:3308,3316` |
| **C. Reactive reads and constructors, generic over the reader closure** | **8.5%** | 11k–25k | `Computed::new` `reactive/computed.rs:71`, `Computed::with` `:148`, `with_borrow` `:172`, `Signal::with`/`with_untracked` `reactive/signal.rs:234,248`, `Signal::update` `:349`, `Effect::new` `reactive/effect.rs:24`, `watch` `effect.rs:98`, `untracked` `reactive/mod.rs:135`, `run_owned` `reactive/mod.rs:174`, `outside_body` `runtime.rs:2467` |
| **D. Handler gate** (`on_click` and the like): every handler closure runs the whole gate | **6.7%** | 5k–35k | `in_owner` `crates/gui/src/element.rs:142` (17,435), `Node::answered`/`owned` `element.rs:2600-2619`, `Kept::call` `engine/turn.rs:541`, `call_out_of` `:568`, `reach_owned` `:591`, `in_turn` `:133`, `thread_turn` `:143`, `dispatch` `:180`, `dispatch_own` `:202`, `attempt` `:792`, `reached` `:605`, `engine::lend` `engine.rs:3663`, std `catch_unwind` |
| **E. Keyed controls** (`each`/`show`): `Rows<T, K>` per row type, with very large bodies (about 1,300 statements per instance) | **5.1%** | 615 | `Rows<T,K>: State` `crates/gui/src/component/control.rs:767` (commit `:782`, referee `:1038`, cold, end_exits `:1012`, placement `:693`, shown_now `:650`), `mount_row` `:1321`, `show` `:219` |
| primitives, shadcn (direct) | 0.15% | | `RadioGroup::item_bound`, `Roving::member_bound`, `Tabs::trigger`, `ButtonPaint::apply`, `Input::map`, `Button::on_click`. Their cost shows up in groups A–D. |
| Rest: std/core/hashbrown not assigned to a group, chatcn's own code, other gui | 45.6% | | Largely downstream of A–E: `Rc::new`, `Weak::drop` and `Box::new` per closure type, plus slice folds. |

### The `in_owner` hypothesis

It holds, but it is the **fourth** cost, not the first. `in_owner` and the gate chain under it make up 6.7%. The
largest single mechanism is the engine-local access chain (A, 23%): every generic gui fn that calls
`runtime::with(|rt| ...)` or `KEY.with(|x| ...)` makes a new closure type for each instance. That one closure type
pulls in about 10 more generic fns, from `runtime::with` down to `Held::read` and std `LocalKey::try_with`. The gate
(D) and bound values (B) pay for chain A again on every call, so erasing A first shrinks B, C and D too.

## Batch 1a: before and after (2026-12-09, phase 4, round 1)

Same tree for both, except the 1a edits (`engine.rs`, `reactive/runtime.rs`, `reactive/mod.rs`, `component.rs`).
Machine load 3.3 to 5.9 (10 cores). Mono stats are written to the agent's build dir
(`/Volumes/Build/shadcn-rs/agents/GUI-MONO/mono-{before,after-1a}/`), not to the repo; codegen was stopped after
the stats were written, as in phase 1.

### Compile (mono stats, chatcn lib, `--features gallery`)

| | items | instantiations | size estimate |
|---|---|---|---|
| before | 94,335 | 2,851,775 | 41,516,807 |
| after 1a | 94,324 | 2,400,867 (0.842x) | 35,416,776 (0.853x, -14.7%) |

The chain rows are gone (`Held::read`, `LocalKey::try_with`/`with`, `EngineKey::access` and its closure,
`gui_tls::with` and its closure: -7.86M together). New per-closure cost is the shell itself: `runtime::with`
+1.04M, its thunk +0.59M, `Option::take` +0.21M, `with_tree` +0.23M. 1a alone does not meet the batch-1 target
(<= 29.0M); 1b-1d were not part of this round.

### Runtime gate (`MONO_COST-MEASURE`, release, min of 5 rounds after a warm-up)

Harness: `crates/gui/tests/mono_cost.rs`. Line for `tools/measures.txt` (FRAME-SLOT holds it; route through the EM):
`SHADCN_RS_AGENT=GUI-MONO cargo test -q --release --locked -p gui --test mono_cost -- --ignored --nocapture --test-threads=1`

| case | instr before | 1a, no inline | 1a + `#[inline]` on `access_dyn` (D265 fallback) | delta |
|---|---|---|---|---|
| read | 846,118,771 | 1,152,155,204 | 1,165,147,184 | **+37.7%** |
| recompute | 350,296,337 | 515,337,430 | 519,571,189 | **+48.3%** |
| dispatch | 495,228,444 | 567,054,949 | 570,421,887 | **+15.2%** |
| rebuild | 97,047,615 | 105,093,949 | 105,548,457 | **+8.8%** |

Counts are identical before and after in every run: read and recompute `setups 0 unmounts 0 bindings 0 alloc 0
frame_alloc 0 bytes 0`; dispatch `alloc 100000 frame_alloc 0 bytes 3620000`; rebuild `unmounts 1 bindings 5000
alloc 41463 frame_alloc 35261 bytes 21864660` (8 bytes of run-to-run jitter both before and after). Before-runs
agree within 0.03% on read and recompute, 0.3% on rebuild.

**The gate fails (read > +3% after the fallback). Per D265 the round stops here; 1a was not dropped.**

Probe, not kept (reverted): `#[inline(always)]` on `access_dyn` changed nothing; adding `#[inline(always)]` on
`gui_tls::with` brought read to 1,002,130,428 (+18.4%) and recompute to 431,579,768 (+23.2%); also forcing
`EngineKey::held` inline changed nothing further. Reading: before erasure every chain fn was instantiated per
closure with a single call site, so LLVM inlined the whole chain into each caller. Per-`T` fns have thousands of
call sites, so the inliner stops at them and the thunk call is not devirtualized. A signal read makes several
runtime accesses, so the cost is several calls plus lost cross-call optimisation per read, not one indirect call
(the D265 estimate assumed one). Recovering it would need the chain force-inlined in release only, which
invariant 6 (no cfg branch for erasure) rules out: the architect's call (D264 revisit clause).

## Batch 1a-prime (D269): hot/cold split plus hoisting (2026-12-09, round 2)

The `dyn` chain is gone: `Held::read`, `EngineKey::access`/`try_access`, `runtime::with`/`try_with` and
`with_tree` are generic over the closure again. Out of line now: the unset fault, the first touch, the capacity
and slot-type faults (`#[cold] #[inline(never)]`), the debug `resolve` (stand-in and registration, per `T`), and
gui-tls's slot lookup (`slot_at`, not generic). Step 3 hoisted every closure handed to the chain out of the
closure-generic fns into non-generic helpers in `runtime.rs` (`alive`, `make_node`, `make_bare`, `set_update`,
`value_of`, `link`, `capture_at`, `running_owner`, `push_cleanup`, `building`, `render_run`, the `trigger_*`
steps) and nested fns (`rendering`, `in_phase`, `making_shared`, `commit`). The release-path ones are
`#[inline]` and the debug-only ones are `#[inline(never)]`. Callers: `Signal::with`, `Computed::new`/`with`,
`Effect::new`, `register`, `Scope::run`, `Render::track`, `run_owned`, `body`, `track_render`, `trigger`,
`commit`.

Steps 2 and 3 were measured together, once, because other agents' edits kept breaking the shared tree between
builds.

### Compile (mono stats, same command)

| | items | instantiations | size estimate |
|---|---|---|---|
| before | 94,366 | 2,851,775 | 41,516,807 |
| 1a-prime | 94,355 | 2,396,034 (0.840x) | 34,043,223 (0.820x, -18.0%) |

The chain rows fall from 56.5k to 21.2k instances (`Held::read` -1.41M, `access::{closure}` -1.28M, `LocalKey`
-1.31M, `gui_tls::with` -1.15M). `runtime::with` falls from 47.3k to 11.9k instances (-0.99M), and
`Computed::new::{closure#1}` is gone (-0.32M). The batch-1 target (<= 29.0M) still needs 1b-1d.

### Runtime gate (`MONO_COST-MEASURE`, release, min of 5 after a warm-up, two runs each)

| case | instr before (pre-1a) | 1a-prime | delta |
|---|---|---|---|
| read | 846,118,771 | 846,133,294 | +0.00% |
| recompute | 350,296,337 | 352,613,934 | +0.66% |
| dispatch | 495,228,444 | 509,506,442 | +2.88% |
| rebuild | 97,047,615 | 98,959,605 | +1.97% |

All four cases are within +3.0%. Setups, unmounts and bindings are identical, and read, recompute and dispatch
are identical in every count. Rebuild's alloc, frame_alloc and bytes moved (41,463/35,261/21,864,660 →
41,439/35,249/19,766,164), and they moved again between two runs of this same code (41,441 → 41,439) as FRAME-SLOT's
layout and frame edits landed in the shared tree. So those moves come from the tree, not from this change: no hoisted
helper allocates, and `register` boxes the cleanup only for a live owner, as before. The "before" column is the
pre-1a tree, and no same-tree baseline was possible without reverting files in the shared checkout. Dispatch's
+2.88% is therefore an upper bound that includes the other tasks' edits to input and focus.

Claim 9, a behaviour change kept as a fix (coordinator decision, r2 review merge; reviewers' caveat: the dispatch
+2.88% baseline is not the same tree). At HEAD, an ownerless `on_cleanup` dropped its closure inside the
runtime's borrow (`register`'s `?` inside `runtime::with`), so a capture whose `Drop` touched a signal hit a raw
`RefCell already borrowed` panic. Now `register` and `runtime::push_cleanup` drop a refused cleanup after the
borrow ends. Pinned by `mono_erasure.rs` `claim_9_*` (write and read on drop). Both tests went red when only
`register` was reverted to HEAD, and green once it was restored.

## Batches 1b and 1c (2026-12-09, task GUI-MONO-1B)

1b: a bound setter is one `Rc<Pair<R, W>>`; its per-(closure, setter) code is the one-liners of `Bound`
(`resolve`, `mount`, `apply`), `BoundOf<T>` (`peek`, `write`, `retarget`) and `source::Watch` (`tracked`,
`watch`). `Mount<T>` (eval, rebind, write, snapshot, is, due, tracked, prepare) is per value type; `set` is a
shell over a per-setter `set_given` and a non-generic `set_bound`; `source::watch` is non-generic over
`&dyn Watch`; `resolve` enters `BindGetting` as a guard (the closure form `bind_getter` is test-only now).
`rebind` matches only the same `Pair<R, W>` (`retarget` downcasts to `Self`), so invariant 3 holds.
1c: `call_out_of`, `reach_owned`, `in_turn` and `turn` are out-slot shells over `called_out`/`reach_erased`
(`#[inline(never)]`, `&mut dyn FnMut()`), `thread_turn`, `dispatch` (now reusing `dispatch_erased`) and
`reached` are non-generic; `attempt` and `contained` keep their generic catch and move their panic paths to
`#[cold] #[inline(never)]` `failed`/`uncontained` (D269 split, not dyn).

Before and after are the same tree apart from these files (`value.rs`, `value/source.rs`, `engine/turn.rs`,
`reactive/runtime.rs`, `reactive/mod.rs`); other agents' chatcn edits were dirty in both. Load 4 to 7, swap
2.8 to 2.9 of 4 GB. Stats in `/Volumes/Build/shadcn-rs/agents/GUI-MONO-1B/mono-{before,after-1b1c}/`.

### Compile (mono stats, same command)

| | items | instantiations | size estimate |
|---|---|---|---|
| before (1a-prime tree) | 94,354 | 2,396,032 | 34,043,227 |
| after 1b + 1c | 94,342 | 2,039,082 (0.851x) | 29,191,511 (0.857x, -14.3%) |
| against phase 1 (41,516,807; 2,851,775) | | 0.715x | 0.703x (-29.7%) |

Largest falls: `Mount<R,W>` eval/rebind/write/snapshot -1.46M, `value::set` -0.51M, `turn::dispatch` -0.39M,
`source::watch` -0.27M, `catch_unwind` -0.19M, `map_err` -0.18M, `bind_getter` -0.18M, `reach_owned` -0.17M.
New per-pair one-liners add about +0.7M (`retarget` 0.21M, `resolve` 0.17M, `apply` 0.09M, `write` 0.06M,
the rest about 0.05M each). Batch 1's target (<= 29.0M, instantiations <= 2.0M) is 0.19M and 39k short before 1d.

### Runtime gate (`MONO_COST-MEASURE`, release, min of 5 after a warm-up; after taken twice)

| case | instr before | after (run 1 / run 2) | delta |
|---|---|---|---|
| read | 846,776,648 | 846,102,483 / 846,080,316 | -0.08% |
| recompute | 352,680,921 | 353,190,562 / 353,188,351 | +0.14% |
| dispatch | 511,711,807 | 511,257,374 / 511,277,840 | -0.09% |
| rebuild | 99,687,831 | 99,862,296 / 100,151,613 | +0.18% / +0.47% |

Counts identical in every case (setups, unmounts, bindings, alloc, frame_alloc). Rebuild `bytes` 19,774,164 ->
19,814,172: +40,008 = 5,000 mounts x 8 bytes (`Mount<T>` holds a fat `Rc<dyn BoundOf<T>>` in place of a thin
`Rc<BoundWrite<R, W>>`) plus the 8 bytes of run-to-run jitter seen before.

### Tests

`mono_erasure.rs` adds classes 1, 2, 3 and 6 for bound setters and 1, 2, 3/19 for the gate, plain and cold;
`bound_setters_seeded.rs` (new, 64 seeds x 40 steps) judges every build and signal toggle against a cold
layout and a model. Broken variants, each run and reverted: `Mount::eval` clearing `last` before the read (class
1 bound went red); `rebind` reusing the cell for any definition (the three class 6 tests and the generator, seed
0 step 11, went red; the allocation test read 2 against 2); `reached` dropping the panic instead of raising it
(class 1 gate went red). `dispatch_kinds` passes plain and cold.

## Batch 2a (2026-12-09, task GUI-MONO-2A): `Signal` and `Computed` reads and constructors

A read is a shell: a per-`T` prologue (`Signal::read`, `Computed::linked`/`current`, `borrow`/`borrowed`), the
`BatchGuard`, the lend entered as the `UserCode` guard (form G), then `f` called directly. No `dyn` on a read and no
closure per `f`. `Computed::new` builds the one `Update` closure it built before, with the body
`Self::store(id, created_at, f())`: per-`T` `store` holds the old body, so a recompute gains a direct call, no
indirect one. `Effect::new` keeps per `f` only the refusal's `drop(f)`, `Stored::by_runtime` and the `Run` closure;
`refused` and `install` are not generic. Per-`T` closures handed to `runtime::with` moved to non-generic helpers
(`make_signal`, `slot_of`, `track_read`, `set_check`, `live_owner`; `notify`/`notify_forced` are free fns).
`watch` enters `untracked` as its guard. The read-while-computing fault is `#[cold] #[inline(never)]`. Statement
order and guard drop order are unchanged (handoff invariant 1); no allocation was added.

Same tree for before and after except these files (`reactive/{signal,computed,effect,mod,runtime}.rs`); other
agents' chatcn and gui layout/list edits were dirty in both. Load 5.3 to 7.3, swap 2.7 of 4 GB. Stats in
`/Volumes/Build/shadcn-rs/agents/GUI-MONO-2A/mono-{before,after-2a}/`; codegen stopped once they were written.

### Compile (mono stats, same command)

| | items | instantiations | size estimate |
|---|---|---|---|
| before (1b/1c tree) | 94,344 | 2,038,532 | 29,208,182 |
| after 2a | 94,331 | 1,829,230 (0.897x) | 26,133,909 (0.895x, -10.5%) |
| against phase 1 (41,516,807; 2,851,775) | | 0.641x | 0.629x (-37.1%) |

Largest falls: `Computed::with_borrow` -0.48M (gone), the access chain under `runtime::with` (`LocalKey::try_with`
-0.36M, `EngineKey::access` and its closure -0.35M, `Held::read` -0.19M, `gui_tls::with` and its closure -0.31M,
`runtime::with` and its closure -0.33M: 47.3k → 26 instances of `runtime::with`), `engine::lend` -0.33M (28,955 →
1,679 instances), `Computed::new::{closure}` -0.33M, `Signal::*::{closure}` -0.29M. New per-`T` code: `store`
+0.17M (1,394 instances), `linked`/`borrowed` +0.08M, `Signal::with_untracked`/`with` +0.11M (the lend inline).
Batch 2's target (<= 24.9M, <= 1.7M instantiations) needs 2b.

### Runtime gate (`MONO_COST-MEASURE`, release, min of 5 after a warm-up; after taken twice)

| case | instr before | after (run 1 / run 2) | delta |
|---|---|---|---|
| read | 846,102,811 | 858,103,365 / 858,106,627 | +1.42% |
| recompute | 353,183,799 | 358,673,994 / 358,693,326 | +1.56% |
| dispatch | 510,948,894 | 511,423,462 / 511,322,324 | +0.09% |
| rebuild | 99,629,593 | 99,858,919 / 99,914,871 | +0.23% / +0.29% |

All within +3.0%. Setups, unmounts, bindings, alloc and frame_alloc identical in every case; rebuild `bytes`
19,838,212 → 19,838,204 / 19,838,220 (the 8-byte run-to-run jitter).

### Tests

`mono_erasure.rs` adds 7 tests (plain and `GUI_COLD_CHECK=1`): class 1 a panicking `Computed::with`/
`with_untracked` reader, a panicking `Signal::with_untracked` reader, a getter whose `T::eq` panics in the store
step; class 2 every reader closure is a lend that ends with its call (a check inside is `Skipped(InUserCode)`, one
after a panicking reader runs), a write inside a computed's reader waits for the read, a getter reading itself is
the misuse fault; class 3 a signal and a computed disposed inside their own reader. The `reactive_graph` generator's
`ReadVia` gains readers that panic once they hold the value (`with`, `with_untracked`). All passed on the tree
before the change (they pin behaviour). Broken variants, run and reverted: the lend guard dropped before `f` in
`Signal::with` (the lend test went red), the batch guard dropped before `f` in `Computed::with` (the write-inside-
a-reader test went red), `store` storing an equal value (the generator went red at step 2 and 3, "effect ran").
Filtered `reactive::` unit tests pass plain and cold (122).

## Batch 1d (2026-12-09, task GUI-MONO-1D): the handler edge

`in_owner` builds the one `Rc` closure it built before, per caller's closure, with the body
`gate.call(&f, e)`: `Gate<R>` (kept kind and owner, fork answer) and its `#[inline(never)] call<E>` over
`&dyn Fn(&E) -> R` are compiled per event and answer type, so `call_out_of`, `Kept::call`, `run_owned` and their
closures are no longer instantiated per handler. `Node::owned`/`answered` call `in_owner` directly with a
non-generic `handler_owner`. `SpanActs::on_*` box `f` once (the allocation they made before) and hand it to a
non-generic `on_*_rc`, so the listener and the `Div` handler it builds are one type. Issue 733 folded: `reached`
catches over a concrete closure that calls the non-generic `lent` (the lend guard and, in debug, `outside_body`
for a callback), so the gate makes one `dyn` call of the user thunk per gated call (two before, three in debug).
A handler call now pays the thunk call and the `&dyn` call of `f`: the same count as before, the fold paying
for the second. A `Span` handler pays one more (its `Rc<dyn>` inside the listener), as D264's 1d shape says.

Tree: LIST-COORDS edited `gui` layout, list and compositor files between my mono-stats before (05:26) and after
(05:49), and `rebuild`'s alloc moved (41,439 → 41,395) with no handler in it. So the runtime before was retaken
on the after tree with the old `in_owner` and `reached` put back by Edit, then the 1d code restored. The mono
diff by item shows only the 1d items moving (largest below). Load 4.8 to 7, swap 2.2 to 2.7 GB. Stats in
`/Volumes/Build/shadcn-rs/agents/GUI-MONO-1D/mono-{before,after-1d}/`.

### Compile (mono stats, same command)

| | items | instantiations | size estimate |
|---|---|---|---|
| before (2a tree) | 94,331 | 1,829,230 | 26,133,909 |
| after 1d | 94,324 | 1,791,302 (0.979x) | 25,722,109 (0.984x, -1.6%) |
| against phase 1 (41,516,807; 2,851,775) | | 0.628x | 0.620x (-38.0%) |

Batch 1's target (<= 29.0M, <= 2.0M instantiations) is met (it was met already after 2a). Largest falls, each
3,487 instances fewer (one per handler closure in chatcn): `Option::map_or_else` -73k, `call_out_of::{closure}`
-59k, `in_owner::{closure#1}` -56k, `answered` -55k, `call_out_of` -49k, `run_owned` -45k, `Kept::call` -14k,
`Option::take` -14k; `in_owner` and `owned` grow by +3k and +22k statements (their bodies are the shells now).
Batch 2's target (<= 24.9M, <= 1.7M) still needs 2b.

**rlib:** the after build ran to its end: `libchatcn-8e281b36f079d58e.rlib` = **2,346,698,000 bytes (2.35 GB)**
(3.20 GB at phase 1; batch 2 target <= 2.0 GB).

### Runtime gate (`MONO_COST-MEASURE`, release, min of 5 after a warm-up; each side taken twice, same tree)

| case | instr before (run 1 / run 2) | after (run 1 / run 2) | delta |
|---|---|---|---|
| read | 858,125,721 / 858,104,365 | 858,087,030 / 858,108,042 | -0.00% |
| recompute | 358,681,251 / 358,717,480 | 358,686,837 / 358,698,099 | +0.00% |
| dispatch | 525,387,120 / 525,435,994 | 526,150,714 / 526,129,329 | +0.14% |
| rebuild | 100,281,747 / 100,347,011 | 100,419,876 / 100,196,907 | +0.14% / -0.08% |

All within +3.0%. Setups, unmounts, bindings, alloc and frame_alloc identical in every case (dispatch alloc
100,000, rebuild 41,395 / 35,227); dispatch `bytes` 3,620,000 both sides, rebuild 19,837,756 → 19,837,756 /
19,837,748 (jitter). (The 2a-tree before, taken at 05:26 before LIST-COORDS's edits, read dispatch 511,766,718;
the +2.8% against it is the other task's, as the same-tree pair shows.)

### Tests

`mono_erasure.rs` adds (plain and `GUI_COLD_CHECK=1`): class 1 a key handler that panics answers unconsumed
(its parent hears the key, the panic reaches the caller); classes 3 and 19 a handler disposes its own handler
owner while it runs (what it made in the owner goes with it, its run goes on, the node's next handler is held,
and a later click runs nothing and a later key goes on to the parent unconsumed); class 3 a bound closure that
disposes its tracked signal's owner during its eval (issue 734). The gate re-entry test now proves its order with
one log (issue 734): a handler's write is not batched, so the effect runs at the write inside the handler, before
the nested `call_out`; the old comment ("the effect runs once the handler is done") was wrong, and the new
assertion went red on it as written. The disposed-before-relayout test is renamed from `..._mid_rebind`. All
passed on the tree before the change. Broken variants, run and reverted: `in_owner` keeping no owner for the
gate (the class 3/19 test went red: the second handler ran after its owner was disposed); `in_owner` answering
the fork answer outside a fork (the class 1 key test and the class 3/19 test went red: the parent did not hear
the key). `dispatch_kinds` passes plain and cold.

## Batch 2b (2026-12-09, task GUI-MONO-ROWS): the keyed `Rows<T, K>` split

`Rows<T, K>` keeps only what reads an item or a key: the typed records, the diff (prefix, suffix, middle map),
the item and index writes, a row's mount, the cold listing, the revival lookup and the referee's own listing. A
non-generic `Core` holds the identity work: the row serial, the exits (`Exits<Id, Leave>`, `Leave` = ident,
record slot, until), the teardown, exit start, revival, exit ends and their order, `merged`, and every referee
check (on `Record`/`Listed` rows the store builds; key text through `&dyn Fn(KeyOf)`, made only for a finding).
Leaving records live in a per-store slab `left: Vec<Option<Kept>>` indexed by `Leave::slot`. Shape is an
inversion of the handoff's: no `dyn` per commit or per mount at all (Leptos `tachys/src/view/keyed.rs`: generic
over the key, it yields an index mapping the rest applies). `mount_row` is split into a non-generic
`row_instance`/`row_made` around the generic call of the view. `StructureStats::store_calls()` (testing
feature) counts entries into the typed store: one per live commit plus one per mounted row.

### Runtime gate (`MONO_COST-MEASURE`, release, min of 5 after a warm-up; each side taken twice, same tree)

The 10k harness is `mono_cost.rs` `rows_*`: an `each` over 10,000 `(u32, u32)` rows keyed by `.0`, one edit and
settle measured per round. Other tasks edited `gui` (app, events, layout) between my first before (06:41) and
after (06:58): dispatch moved +1.9% with no control code in it. So the before was retaken on the after tree with
HEAD's `control.rs` put back by Write (plus a `store_calls` stub), then the split restored (sha1 checked).

| case | before (run 1 / run 2) | after (run 1 / run 2) | delta | store_calls |
|---|---|---|---|---|
| rows_same | 20,766,671 / 20,765,518 | 21,105,858 / 21,105,606 | +1.6% | 1 |
| rows_append | 20,668,561 / 20,662,254 | 21,096,155 / 20,987,506 | +1.6% | 2 (1 mount) |
| rows_move | 32,535,556 / 32,510,518 | 32,658,245 / 32,629,445 | +0.4% | 1 |
| rows_remove | 24,045,053 / 24,048,324 | 24,371,144 / 24,370,281 | +1.3% | 1 |
| rows_reverse | 30,331,959 / 30,334,228 | 30,443,048 / 30,480,760 | +0.4% | 1 |
| dispatch | 537,439,955 / 537,432,812 | 537,361,968 / 537,334,148 | -0.0% | |
| read | 858,121,315 / 858,109,229 | 858,113,646 / 858,090,651 | -0.0% | |
| rebuild | 100,517,340 / 100,654,345 | 100,490,889 / 100,326,392 | -0.2% | |
| recompute | 358,550,694 / 358,534,224 | 358,530,581 / 358,527,464 | -0.0% | |
| write (new, issue 738b) | 675,065,125 / 675,059,085 | 675,083,496 / 675,091,506 | +0.0% | |

All within +3.0%; store_calls = 1 + mounts in every rows case. Setups, unmounts, bindings, alloc and frame_alloc
identical in every case. `bytes` rises by 111 in rows_remove (3,474,178 → 3,474,289) and about 105 in rebuild
(which removes a row): the teardown's per-gone vectors carry `Gone` (24 B) and `Option<usize>` slots instead of
`usize` and `bool`; same allocation count. The +1.6% on an unchanged recommit is likely the store/core call
boundary (`diff`, `tear_down`, `merge_exits` are out of line now); not profiled.

### Compile (mono stats)

`cargo rustc -p chatcn --lib --features gallery -- -Zdump-mono-stats=... -Zdump-mono-stats-format=json`. The
first after run hit a full `/Volumes/Build`; rerun once the volume was cleared (load 4.6, swap 2.4 GB at start;
swap peaked at 5.5 GB during chatcn codegen and fell back to 3.5 GB). Stats in
`/Volumes/Build/shadcn-rs/agents/GUI-MONO-ROWS/mono-{before,after}/`.

| | items | instantiations | size estimate |
|---|---|---|---|
| before (1d tree, 06:31) | 94,324 | 1,791,311 | 25,722,209 |
| after 2b | 94,234 | 1,334,040 (0.745x) | 17,694,257 (0.688x, -31.2%) |
| against phase 1 (41,516,807; 2,851,775) | | 0.468x | 0.426x (-57.4%) |

Batch 2's targets (<= 24.9M, <= 1.7M) are met. `gui::component::control` items alone fall 1,800,923 →
936,862; the rest is the std generics the per-`(T, K)` identity code pulled in, now compiled once: `slice::Iter::
fold` -584k, `Rows::referee` -317k, `HashMap::extend` -223k, `LocalKey::try_with` -185k (the per-type `bump`
closures), `Rows::commit` -168k, the stable sort of ended exits -159k and -151k, `map_fold` -144k. The new typed
pieces add little: `Rows::diff` +85k, `revive` +33k, `record_shown` +30k, `write` +17k.

**rlib:** the after build ran to its end: `libchatcn-c78a37899131a684.rlib` = **1,717,364,624 bytes (1.72 GB)**,
from 2.35 GB (0.732x; 3.20 GB at phase 1; batch 2 target <= 2.0 GB met).

### Tests

`mono_erasure.rs` 2b section (plain and `GUI_COLD_CHECK=1`): class 1 a row view that panics is held and tried
again; class 1 a key fn that panics keeps the rows; class 2 a row that writes the source (an effect's write lands;
a view's direct write is the misuse fault "a render wrote live state", and the list goes on); class 3 a cleanup
disposes what the source reads mid-commit; class 8 moves while the commit is held (the list in a leaving branch)
land on revival; class 11 equal keys are rows by occurrence. New seeded generator `rows_seeded.rs` (48 seeds × 24
frames: insert, remove, move, payload, reverse, duplicate, replace, clear; panicking views and key fns; rows with
a 100 ms exit; an identity model independent of the commit) checks texts, node identity and views == cleanups.
`k4d_presence` (18) and `duplicate_keys` pass cold; `gui-pbt` `keyed_each` passes plain and cold (read-only).
Broken variants, run and reverted:
- V1 `held` never cleared: the class 1 view test (referee: "the row of key 2 says index 2, the source 1"), the
  class 2 test and the generator (seed 2) went red.
- V2 no item/index write on revival: the generator went red (seed 4, "holds an item the source no longer has",
  "says index 2, the source 4"); the class 8 test does not see it (it revives the `show` branch, whose item and
  index do not change).
- V3 a leaving row's record dropped from the slab: class 8 and the generator went red ("a leaving row has no
  record of its key").
- `component::slice_tests::a_sleeping_layer_woken_after_another_opened_paints_above_it` fails ("Some(2) over
  Some(7)") with the split and also with HEAD's `control.rs` code put back by Write on the same tree (then the
  split restored, sha1 checked): not 2b's; filed to SCROLL-SPACE.
- Issue 738a: `Signal::with_untracked` swallowing a reader's panic: gui-pbt `reactive_graph` went red at
  "step 0 ReadVia(0, 5, 0): a panicking reader of node 0" (signal.rs reverted, no diff).

### Round 2 (review findings)

The same-tree before is HEAD's `Rows` used as a temporary module that `Desc::fresh` picked when
`GUI_MONO_BEFORE` was set. The module and the switch were removed after these runs.

- **Key drop order (class 4).** In the split, clearing `[1, 2, 3]` dropped the keys as `[1, 2, 3, 3, 2, 1]`,
  where HEAD gave `[3, 2, 1, 3, 2, 1]`. `Rows::tear_down` is generic again, following HEAD: rows go in reverse,
  and each record is dropped right after its own `finish_row`. A leaving row's exit is started by
  `Core::start_exit`. `Rows::end_exits` drops each ended record after `Core::end_one`. Test:
  `class_4_a_cleared_list_drops_each_key_after_its_own_teardown` (red on the split, green now).
- **Bytes per removed row.** `Diff::gone` is a `Vec<usize>` again, nominations a `Vec<bool>`, and there is no
  slot vector. `removing_rows_allocates_what_it_did_before_the_split` removes 1,024 of 2,048 rows (debug, with
  measured and cold passes):

  | | bytes |
  |---|---|
  | HEAD | 740,625 |
  | split r1 | 780,529 (red) |
  | split r2 | 740,625 |

  MONO_COST `bytes` now equals before in every rows case: 3,474,210 in `rows_remove`. Rebuild matches before
  within ±8 in 9 of 10 samples (19,965,868 to 19,965,892). One sample showed +4,104 B and 2 extra
  allocations, and that did not repeat in 4 more pairs.
- **`store_calls` counts at the call sites.** The count is taken by the callee: `State::commit` and the view
  closures that `each`, `Show` and `dynamic_view` build. It is no longer taken inside `tally`.
  Broken variant V4 adds an uncounted-by-the-store `desc.view` call per kept row. With it, `rows_same` and
  `rows_move` read 10,001 against 1 and fail. The variant was reverted.
- **Class 8 revival in the list.** `class_8_rows_revived_in_the_list_keep_their_records` (plain and cold):
  - rows 1 and 2 leave;
  - 1 revives with a new payload and a new index;
  - 3 leaves and reuses 1's slot;
  - 3's exit ends while 2's still plays;
  - 2 revives at index 0.

  The result is `["k2 p9 i0", "k4 p0 i1", "k1 p7 i2"]`, and row 2 keeps its node.

MONO_COST, release, two runs per side, same tree:

| case | before (run 1 / run 2) | after (run 1 / run 2) | delta | bytes |
|---|---|---|---|---|
| rows_same | 20,765,713 / 20,766,921 | 21,134,535 / 21,134,813 | +1.8% | = |
| rows_append | 20,669,315 / 20,669,079 | 21,126,922 / 21,111,844 | +2.2% | = |
| rows_move | 32,541,442 / 32,518,675 | 32,925,735 / 32,895,726 | +1.2% | = |
| rows_remove | 24,045,701 / 24,048,600 | 24,399,922 / 24,413,652 | +1.5% | = |
| rows_reverse | 30,348,007 / 30,357,970 | 30,707,399 / 30,700,955 | +1.2% | = |
| rebuild | 100,550,690 / 100,947,814 | 100,519,562 / 101,748,539 | -0.0% / +0.8% | ±8 |

Every delta is within +3.0%. Setups, unmounts, bindings, alloc and frame_alloc are identical, and
store_calls = 1 + mounts.

**Mono stats** were taken at load 7.4 and swap 2.2 GB, in `mono-after-r2/`:

| | size | instantiations |
|---|---|---|
| r1 | 17,694,257 | |
| r2 | 18,267,265 | 1,382,576 |
| change | +573,008 | |

`gui::component::control` accounts for +94,711 of the size rise (+0.5%). The generic `tear_down` adds +93k and
`end_exits` +44k; `commit` falls -50k. The other +433k is outside `control`: other agents' edits since r1. The
result is still -29% against the 1d before.
