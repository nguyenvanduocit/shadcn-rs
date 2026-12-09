# RANDOMSTATE-AUDIT: hash order never reaches what the engine does (issue 138, D280)

Architect, 2026-12-09. Lane: **engine** (reactive and check contract, ADR-0034 S9, ADR-0028 replay). This note is
canonical for task RANDOMSTATE-AUDIT. Decision row: **D280**. It builds on ADR-0034 (S2 fault order, S6 identity
per world, S9 per-element disposal), ADR-0028 (a frame can fork in release) and ADR-0023 (verification by thread,
seed and phase). It amends ADR-0034 with a D280 section. Failure class 4 ("Unordered iteration") is the class it
closes. Class 14 ("Lint holes") is the class its guard must answer.

## Goal, invariant, owner, workload

- **User-visible goal.** A field log replayed on the same build gives the same destructor order, fault report,
  callback order and log text as the run that recorded it. A check (cold frame) that faults while it disposes
  names the same first fault on every run. Today several engine maps are seeded per process and, for foldhash, per
  instance. In foldhash the per-hasher seed comes from a stack address plus a counter
  (`~/.cargo/registry/.../foldhash-0.2.0/src/seed.rs:22-70`, `src/fast.rs:132-139`). In std the `RandomState` keys
  come from the OS. Any order taken from these maps can differ from run to run.
- **Invariant (owner: gui `engine` for the check drain and `gui::hash`; gui `reactive`, `component` and `holder` for
  their own drains).**
  1. *Reproducible.* No map or set in `gui`, `primitives` or `shadcn` has a hasher seeded by the process, the OS,
     an address or a counter. Its iteration order depends only on the build and the history of operations on it.
  2. *Defined.* Wherever the engine runs app code or reports faults while it walks a map (teardown, cleanup, drop,
     a user predicate), the order comes from a sequence the engine owns: reverse first insertion, or ascending
     engine key. It never comes from the hasher or from the operation history. A caller's key type never needs
     `Ord`.
  3. *Caller maps.* The engine takes apart only containers whose order it owns: `Vec`, `VecDeque`, `BTreeMap`, and
     `HashMap` or `HashSet` with the `gui::hash::Fixed` hasher. A `[Fresh]` piece that holds a std `RandomState`
     map does not compile, and the error message names the fix.
- **Workload.** A check that disposes 10^4 reactive nodes, each with a cleanup. `Keyed` memos of 10^4 caller keys
  (select option nodes, calendar days, command items) that are retained on each data change. ForkMaps of tens of
  entries. Maps on the per-frame path (layout, compositor, GPU plan, access) hold up to 10^6 entries and are hashed
  on every frame.
- **What would change the decision.** If field data showed a string-keyed engine map fed by untrusted text (a
  streamed answer) degrading through collisions, that map would get a seeded hasher whose seed comes from
  `gui::random` (logged, so replay holds). If replay across targets with different pointer widths or endianness
  were required, fixed hashing would not be enough for caller-owned hash maps. Round 2 gives context values a
  defined drop order (O16).

## Audit

Method: a scan of every non-test source file in `crates/gui/src`, `crates/primitives/src` and `crates/shadcn/src`
for iteration (`iter`, `iter_mut`, `keys`, `values`, `values_mut`, `drain`, `retain`, `into_iter`, `into_values`,
`for .. in`) over a name declared as `HashMap` or `HashSet` (63 sites). `refx class 4` and grep supplied the other
hash users: `engine_local!` pieces holding maps, `Parts` impls, and maps keyed by an address. Each site below is
classified. Tier 1 (fixed hasher) is the backstop for every site, including those not listed. Tier 2 (defined
order) is required where the order reaches app code or fault reports.

### Order-observable (fixed by D280)

| # | Site | What leaks | Fix (tier) |
|---|---|---|---|
| O1 | `crates/gui/src/reactive/runtime.rs:3674-3695` `drain_cold` walks `log.logged_nodes.keys()` (std `HashMap`, `:3543`) | Boxes the cleanups, values, updates, runs and checks of logged nodes in bucket order. `drop_each` (`engine/frame.rs:448-454`) drops them in that order and reports faults "in order", so user `Drop` order and the first fault vary per process. | Tier 2: walk by first-log index (the map's value is `undo.len()` when the node was first logged, `:3616`), in **reverse**. Fork nodes are made after every log entry, so they go first, in reverse creation order. |
| O2 | `crates/gui/src/component.rs:1048-1062` `drain_cold` collects `log.logged` (std `HashSet<usize>`, `:735`) | Boxes component instances (their drops run cleanups) in bucket order. | Tier 2: record the first-log sequence per slot (`logged: Map<usize, u32>`, or a `Vec` beside the set) and drain in reverse. |
| O3 | `crates/gui/src/holder.rs:1162-1192` `Keyed::retain` | Calls the user's `keep` and `K::clone` in the order of `Layered::iter` (`:788-805`, std `RandomState` maps, `:16`, `:733-737`). The predicate is user code, so its call order is observable. | Tier 2: sort `held` by `Entry::generation` (issue order, `:907-919`) before calling `keep`. Drop `gone` in reverse generation order. |
| O4 | `crates/gui/src/holder.rs:880-895` `Layered::parts`, then `engine.rs:1722-1739` `map_apart` (check drain). The live drop of a memo (a `MemoBox` freed with its scope) drops `Rc<HashMap>` whole. | Caller keys `K` are dropped in bucket order, both in the check drain and live. | Tier 2: take the entries out, sort by generation **descending**, then one box each (check) or one drop each (live). Only when `needs_drop::<K>()`; otherwise drop whole as today. After this, `map_apart` has no generic caller and goes. |
| O5 | `crates/gui/src/engine.rs:2134-2156` `ForkMap::drain` iterates `map.into_values()` of the overlay (foldhash, per-instance seed, `:1886-1891`) | Overlay values (`AppHandle<dyn Fn()>` in `primitives/src/tooltip.rs:215`, `AppHandle<dyn Any>` in `component.rs:2860`, signals) are split into boxes in bucket order. | Tier 2: entries by **ascending key** (add `Ord` to the sealed `ForkKey`: every sealed key type, integers, `char`, `bool` and `TypeId`, is `Ord`), then `displaced` in push order. This is the same "handle order" rule as `interact.rs:228-229`. |
| O6 | `crates/gui/src/engine.rs:1616-1661` `Parts for HashMap<K, V, S>` and `HashSet<K, S>` with the caller's `S` | A `[Fresh]` piece's map of values with drop code is drained in the bucket order of a hasher the caller chose. With std `RandomState` that order comes from OS randomness and cannot be recovered from the field log. This is the residue of issue 138. | Tier 1, enforced by type: implement `Parts` only for `S = gui::hash::Fixed`, and put `#[diagnostic::on_unimplemented]` on `Parts` naming `gui::hash::Map`, `BTreeMap` or `Vec`. Inert maps keep the whole-box path. Defined order is the caller's choice: `Vec` or `BTreeMap`. |
| O7 | `crates/gui/src/component.rs:589` `type Context = Rc<HashMap<TypeId, Rc<dyn Any>>>` (std `RandomState`) | User context values drop in bucket order when the last `Rc` goes. | Tier 1 uses `gui::hash::Map`. Round 2 also defines the drop order (O16). |
| O8 | `crates/gui/src/access.rs:1565-1580`, the whole-tree comparison | The first mismatching node named in a cold-check fault is in foldhash bucket order, so the fault text varies per process. | Tier 2 (debug path, cheap): compare in ascending `NodeId` order. |
| O9 | `crates/gui/src/gpu/frame.rs` initial `check_output_clip` (debug or `cold_plan`) | Multiple invalid layers compete for the first assertion. | Ascending layer ID, as in incremental revalidation. |
| O10 | `crates/gui/src/engine.rs` `ForkSlab::take_fork` | Live shadows run caller destructors and order faults by bucket. | Split shadows in ascending slot and generation order. Displaced and fork-owned entries retain their sequence. |
| O11 | `crates/gui/src/reactive/selector.rs` sweep, release and last-table drop | Sweep and release dropped the caller's keys while the table was borrowed, in bucket order. The fallback last-table drop also owns keys. | Extract key and flag together. Drop each key and dispose its flag in arena order after releasing the borrow. |
| O12 | `crates/gui/src/holder.rs` retain snapshot and old layer fold | Key clones ran before sorting. Folding tombstones could run caller Hash, Eq and Drop in bucket order with a mutable memo borrow. Reissue kept the equal tombstone's key object. | Sort borrowed entries by generation and then clone. Use one live table and an overlay whose tombstones are engine generations. Remove in reverse issue order, take caller keys out before releasing the borrow and drop them after it. The overlay stores the reissued key itself. |
| O13 | `crates/primitives/src/tree.rs` propagation and owned tree indexes | The propagation membership set dropped caller keys and called Hash/Eq while retaining in bucket order. Row, parent and mixed-state caches also owned caller keys. | Use borrowed membership and traverse selected keys in vector order. Owned indexes drain by reverse first insertion. |
| O14 | `crates/gui/src/layout/write.rs` row-role reporting and `crates/gui/src/layout/frame.rs` retained row-role faults | Nominee and retained fault bucket order reach field diagnostics and the fault iterator. | Sort only newly emitted faults and sort retained faults when requested, both by ascending node ID. |
| O15 | `crates/gui/src/engine.rs` last live `ForkMap` drop | The live map can run app destructors in bucket order as its owner ends. | Drop in ascending engine-key order, skipping the sort for inert values. |
| O16 | `crates/gui/src/component.rs` last context-table drop | The last context handle runs user destructors. Fixed hashing alone preserves bucket order for one operation history. | Drop in ascending engine-owned `TypeId` order. |
| O17 | `crates/primitives/src/tabs.rs` tab bounds and present-tab scratch table | The bounds table called Hash/Eq and dropped keys as it retained them. Scratch clearing dropped cloned keys in bucket order. | Use borrowed scratch membership. Ask about absences in issue order, then extract and drop in reverse issue order, outside the signal update. The last table has the same teardown order. |
| O18 | `crates/primitives/src/select.rs` indexed option positions | The positions cache owned caller values and dropped them by bucket. | Tear them down in ascending option position. |
| O19 | `crates/gui/src/component/control.rs` leaving-key index | Cold copies cloned keys by bucket, and dropping or clearing the whole index did the same for destructors. | Share keys during cold copies. Drop handles in ascending engine instance order. |
| O20 | `crates/gui/src/chunk/runtime.rs` chunk eviction, cold reset and renderer teardown | Eviction and reset dropped caller-provided chunk state in bucket order. The renderer also owns caller-defined kind implementations. | Ascending chunk key for chunk state and ascending engine `KindId` for implementations. |
| O21 | `crates/gui/src/layout/mod.rs` `LayoutTree::repair` | Returning unreachable IDs and extra slots in bucket order changes which IDs and slots a retry issues. Releasing an extra also drops its retained state. | Release in ascending `NodeId` order. The layout generator varies insertion order and hash seed, then checks retained destructor order and actual ID and extra-slot reuse. |
| O22 | `crates/gui/src/gpu/frame.rs` `check_plan` | Multiple layer mismatches in the cold-plan comparison compete for the first reported layer. | Compare by ascending layer ID. A broken plan with two bad layers must name the lowest ID under both hash seeds. |

### Already ordered (no change; these are the precedents)

- `crates/gui/src/interact.rs:218-240` `sweep_waiters` sorts by handle before disposing: "the arena's free list,
  and the ids made after, stay the same on every run (ADR-0034, S6)".
- `crates/gui/src/access.rs:699-701` sorts `relating` by id. `crates/gui/src/gpu/frame.rs:1543-1548` sorts
  `LayerStage`s by effect. `crates/gui/src/inspect.rs:305-321` sorts `moved_among`.
- `crates/gui/src/focus.rs:403-415` and `crates/gui/src/mailbox.rs:343-344` sort test summaries.
  `crates/primitives/src/splitter.rs:1351-1352` sorts `before_collapse`.
- `crates/gui/src/mailbox.rs:230,271-290` `Boxes::parts` walks `by_place`, a `BTreeMap`. `engine.rs:1573-1588`
  takes a `BTreeMap` apart in key order.
- `crates/gui/src/engine/frame.rs:421` drains registry records in reverse registration order.
  `crates/gui/src/reactive/runtime.rs:1849,1964` dispose `owned` (a `Vec`) in reverse.
  `crates/gui/src/component.rs:1874-1886` walks the `order` `Vec` and only looks `terminal` up.

### Order-irrelevant (the proof for each)

- **Membership or lookup only, never iterated:** `component/control.rs:2261` `REPORTED`,
  `primitives/src/progress.rs:40`, `primitives/src/context.rs:43`, `engine.rs:2978` `ID_CURSORS` (address-keyed,
  lookup only), `canvas/mod.rs:841-853` `Labels::get` (address-keyed, lookup only). Inert values are also dropped
  as one box with no app code (`Parts::inert`, ADR-0034 S9).
- **Union of unique keys:** `canvas/mod.rs:857-872` `Labels::with` merges with `entry().or_insert` over keys that
  are unique per layer. The result does not depend on order.
- **Independent per-entry writes, no app code:** `motion.rs:1148-1152` `finish_all` (`end_runs` only clears
  fields, `:1066-1081`); `gpu/frame.rs:1405-1415` (a boolean OR into `republish`).
- **Pure per-entry predicates over engine-only values** (GPU buffers, weak refs, counters; their drops run no app
  code and change no pixel or log): `cache.rs:47`, `chunk/store.rs:592`, `gpu/world.rs:316`, `gpu/slug.rs:121`,
  `style.rs:1514`, `access.rs:833-850` (integer sums commute).
- **Order-free reductions:** `shadcn/src/sonner.rs:255` (`max_by_key` over unique keys).
- **Out of this audit:** `crates/gui-display` (the ADR-0029 OS boundary; what it hands up is recorded as input at
  the boundary), `crates/gui-telemetry/src/incidents.rs` (membership only; upload order comes from `read_dir`, not
  a hash), and `crates/chatcn` (port lane: follow-up task below).

The other scanned sites (layout, compositor, presence and control index maps) build a `Vec` order from the tree or
a list and use the map only to look up. Tier 1 covers any of them that this audit misclassified. A misclassified
site that reaches output compared against cold also shows up as a cold mismatch, and now it shows the same way on
every run instead of flaking.

## Peer note

| Peer | How teardown and hash order stay deterministic | What we take |
|---|---|---|
| Bevy | Its collections default to `FixedHasher`, a foldhash `FixedState` with a constant seed (`references/bevy/crates/bevy_platform/src/hash.rs:12-31`). Its `HashMap` wraps hashbrown so that the default is fixed: "determinism by default with an acceptable compromise to denial of service resistance" (`references/bevy/crates/bevy_platform/src/collections/hash_map.rs:1-5`). | Tier 1, with the same crate and the same trade-off. |
| Leptos | An owner keeps cleanups in a `Vec` and runs children first, then its own cleanups in push order (`references/leptos/reactive_graph/src/owner.rs:543-547`, `:625-648`). Contexts sit in an `FxHashMap<TypeId, ..>` (`:8`, `:546`). rustc-hash is unseeded, so context drop order is reproducible per build but not defined. | Defined order for cleanups. Context uses its existing engine `TypeId` for the order (O16). |
| Vue | `EffectScope.stop` stops effects, then cleanups, then child scopes, each in array (insertion) order (`references/vuejs/packages/reactivity/src/effectScope.ts:162-182`). | Teardown order is a sequence the runtime owns, never a hash. |

The gap none of them close: a drain of **caller-generic keys with no `Ord`** (`Keyed<K, _>`, `[Fresh]` maps) in a
defined order. Bevy only makes it reproducible, and Leptos and Vue never hold caller keys in their teardown sets.
We close it with the engine's own sequence numbers (`Entry::generation`, the check log index), which already
exist. The caller's key is never compared.

## Decision

### Tier 1: `gui::hash`, a fixed hasher everywhere in the engine

- New public module `gui::hash` with `Fixed` (a `BuildHasher` over `foldhash::fast::FixedState` with a constant
  seed, as Bevy does), `Map<K, V> = std::collections::HashMap<K, V, Fixed>` and `Set<K> = HashSet<K, Fixed>`.
  `foldhash` is already a gui dependency (`crates/gui/Cargo.toml:65`, 0.2.0). No new crate.
- `Fixed` holds its `FixedState` (8 bytes). `Default` uses the constant seed. Under `cfg(any(test, feature =
  "testing"))`, `Default` reads `gui::testing::hash_seed()` instead (an `engine_local!` `[Shared]` cell whose
  default is the constant), and `gui::testing::with_hash_seed(seed, f)` sets it. The seed is read **once per map at
  construction**, never per hash. Release builds read a constant.
- Every `HashMap` or `HashSet` in `gui`, `primitives` and `shadcn` (src and tests) becomes `gui::hash::Map` or
  `Set`. This includes the `foldhash::HashMap` and `foldhash::HashSet` aliases, which use foldhash's random state.
- **Guard (cheap, compiler-resolved).** Add `disallowed-types` to `crates/gui/clippy.toml`,
  `crates/primitives/clippy.toml` and `crates/shadcn/clippy.toml` (the last two stay identical, per
  `component_lints.rs:1337-1340`): `std::collections::HashMap`, `std::collections::HashSet`,
  `std::collections::hash_map::RandomState`, `std::hash::RandomState`, `foldhash::HashMap`, `foldhash::HashSet`,
  `foldhash::fast::RandomState`, `foldhash::quality::RandomState`. Reason: "iteration order varies per process; use
  gui::hash::{Map, Set} (D280)". The two alias definitions in `gui::hash` carry `#[expect(clippy::disallowed_types,
  reason = ..)]`. Clippy resolves paths through `use .. as`, relative paths and macro expansions, which answers
  class 14 by construction. The handoff asks for a red proof of each spelling.
  `gui::random::fresh` also has a local expectation for the existing process entropy source. It supplies the recorded
  random seed and constructs no collection.
  Both foldhash `SeedableRandomState` types and `SharedSeed::global_random` are banned as well.
  The component lint rejects file, crate and module scopes on `allow/expect(clippy::disallowed_types)`,
  including under `cfg_attr`, so an exception for one banned type cannot hide another across a module.
- **No iteration lint.** `clippy::iter_over_hash_type` sees only `for` loops, not iterator chains (O1 is a
  `.keys().map(..)` chain), so it would be a class-14 hole that looks like a guard. With tier 1 enforced by type,
  replay holds at every site anyway. Tier 2 is enforced by the drain-order tests and the review checklist.

### Tier 2: a defined order where app code or faults are reached

The order is **reverse first insertion** (the latest made is dropped first). This matches live reactive disposal
(`runtime.rs:1849`) and the registry drain (`engine/frame.rs:421`). Where the engine holds no insertion sequence,
the order is ascending engine key (`ForkKey` and slot ids), as `interact.rs:228-229` already does. O3 (`retain`)
asks in issue order, then drops in reverse. The audit table records each site's order and ADR-0034 records the
D280 rule for future drains.

### Caller-owned maps

- **In an engine piece** (`[Fresh]`, `[Fork(log)]`): accepted only if the engine owns the order (O6). `ForkMap`
  keys are already sealed engine types. A `[Fresh]` std `RandomState` map is a compile error that names
  `gui::hash::Map`, `BTreeMap` or `Vec`. Today's in-tree users move: `primitives/src/number_format.rs:226`,
  `progress.rs:40`, `context.rs:43`, `gui/src/engine/disposal_cost.rs:40-41`.
- **In app code the engine never walks** (an app's own `HashMap` in its closures): the app's own order, the same
  class as an app calling `rand` directly. The engine cannot see it and does not promise it. `gui::hash` is
  offered, and the `primitives`/`shadcn` clippy configuration is the template an app may adopt. This is not
  "hostile" under the threat model. It is simply outside the engine. The `gui::hash` docs state it.

### Cost

- Per read and per hash: none added. `Fixed` uses the same `FoldHasher` as today's foldhash maps with a constant
  in place of a loaded global seed. std SipHash maps become foldhash maps, which is faster.
- Memory: `Fixed` is 8 bytes per map (std `RandomState` is 16). O2 adds a `u32` per logged slot, and only in a
  check.
- Tier 2 sorts run only at teardown or in `Keyed::retain`: O(n log n) on `u64` keys, only for entries with drop
  glue (O4) or for the whole retain set (O3; it already collects O(n)). The check drain is the cold path. The
  performance-dx-lead is consulted on `Keyed::retain` (called on a data change by select, command, calendar and
  tree, not per frame). Numbers from `engine/disposal_cost.rs` are recorded before and after, not gated (D114). A
  change above +20% is filed.
- HashDoS: the seed is public. Engine keys are ids. String keys come from app data, and a local GUI is not a
  network-facing table. Revisit condition above.

## Failure classes this touches (red first)

| Class | Test |
|---|---|
| 4 Unordered iteration | For each tier-2 site, run the same scenario under two hash seeds (`with_hash_seed(A)` and `(B)`). Its observable log (drop order of logging values, `keep` call order, fault `later` order, mismatch text) must be **equal across the two seeds and equal to the model's defined order**. The Round 1 and Round 2 reports list the red results. |
| 1 Panic part-way | O1, O2, O4 and O5 with two values whose drops panic: both are faults, the first in model order is the report and the second is in `later`, the same under both seeds. Every other value is still dropped once. |
| 2 Re-entry | A `keep` predicate (O3) that reads the same `Keyed` (`peek`) and writes a signal: no borrow panic, the call order is unchanged, and an identity issued during `retain` stays (`holder.rs:1179-1185` rule). |
| 3 Disposal mid-flight | A scope that owns a `Keyed` and is disposed inside its own `retain` predicate: retain ends, keys drop once in reverse issue order, no fault. |
| 11 Referee shares the path | The model order is computed from the test's own insertion log, never from the engine's generation or log index. Broken variants, each shown red and then removed: (a) O1 drain without the sort; (b) O3 retain in `Layered::iter` order; (c) O5 drain in overlay order; (d) `Fixed::default` seeded per instance (the two-run reproducibility test for tier-1 sites must go red). |
| 14 Lint holes | For each banned spelling, a probe line shown flagged by `cargo clippy` and then deleted: a direct path, `use std::collections::HashMap as M`, `use std::collections::{self as c}; c::HashMap`, `std::collections::hash_map::HashMap`, a `macro_rules!` that expands to the type, `foldhash::HashMap`, and `HashSet` in each form. A probe that writes `gui::hash::Map` must pass. `component_lints.rs` gains a test that the three clippy files carry the D280 entries. |
| 13 Growth | `Keyed::retain` over 10^4 kept keys has two reserved buffers, one for sorting borrowed entries and one for the owned snapshot that outlives the borrow. Teardown of 10^4 owned keys reserves one buffer. Neither path allocates per key. |

## Tests, generator, referee

1. **Seeded generator (reactive and check area).** Extend V3, `generated_checks_end_as_the_decisions_say`
   (`crates/gui/src/engine/verify.rs:408`; model `expect` `:256`, runner `run` `:334`, step kinds `kind` `:390`).
   New step kinds:
   - a reactive node with a drop-logging cleanup, written in the check (O1);
   - a component instance logged in the check (O2);
   - a `Keyed` issue, a `Keyed::retain` by a seeded mask with logging keys, and the memo's scope ending (O3, O4);
   - a `ForkMap` write with a drop-logging value (O5);
   - a `[Fresh] gui::hash::Map` insert with a drop-logging value (O6, tier 1);
   - a live `ForkSlab` shadow, selector queries that cross its sweep boundary, and check reissue of a masked
     live memo key after prefilling past the former 64-entry fold threshold (O10–O12);
   - a flag making any of these drops panic.

   `expect` computes the expected drop log and fault order from the step list (tier-2 rules). Every generated
   sequence runs under two hash seeds. The referee asserts that the tier-2 log is equal across seeds and equal to
   `expect`, and that the tier-1 (`[Fresh]` map) log is the same multiset across seeds and identical in two runs at
   one seed. Round 2 restores 300 operation seeds. The reports list the broken variants and their failures.
2. **Compile-fail doctest** on `Parts`: a `[Fresh] static M: RefCell<std::collections::HashMap<u8, Box<T>>>` is
   refused. `crates/gui/tests/fork_owns_only_its_own.rs:50` (`HashMap<u8, u8, AppHasher>`) becomes that doctest,
   because a caller hasher is no longer accepted.
3. **Repro for the issue:** `fresh_map_teardown_is_the_same_under_two_hash_seeds` in `engine.rs` tests, red on HEAD
   through O6 (std `RandomState`, two engines in one process).

## Files

- `crates/gui/src/hash.rs` (new), `crates/gui/src/lib.rs` (`pub mod hash`), `crates/gui/src/testing.rs`
  (`hash_seed`, `with_hash_seed`).
- `crates/gui/src/engine.rs` (O5, O6, `map_apart` removal, `ForkKey: Ord`, `on_unimplemented`), `holder.rs` (O3,
  O4), `reactive/runtime.rs` (O1), `component.rs` (O2, O7), `access.rs` (O8), `engine/verify.rs` (generator),
  `engine/disposal_cost.rs`.
- `crates/primitives/src/number_format.rs`, `progress.rs`, `context.rs` (O6 callers).
- `docs/api/gui.txt` (snapshot), `docs/adr/0034-a-check-switches-worlds-without-running-app-code.md` (D280
  section, done), `docs/failure-classes.md` (class 4 example, done).
- Follow-up (RANDOMSTATE-BAN, mechanical): the remaining `HashMap`/`HashSet` sites in gui, primitives and shadcn,
  src and tests, and the three `clippy.toml` bans. chatcn is filed as an issue for its port lane.

## Alternatives rejected

- **`indexmap` for every engine map** (insertion order everywhere). It is already in the lock graph, so the
  dependency would cost nothing. But every map pays an extra index vector, `swap_remove` reorders and
  `shift_remove` is O(n), and the guarantee is needed only at the six tier-2 drains, which already own a sequence
  number. Rejected as complexity without a named guarantee.
- **`K: Ord` on `Parts` for maps, sorting caller keys at drain.** This runs user `Ord` inside the check drain
  (ADR-0034 keeps app code out of the switch except for drops). It refuses the `TypeId`-free generic keys that
  issue 138 names, and a lying `Ord` would break it. Rejected.
- **Fixed hasher only, no tier 2.** Reproducible on replay, but the order of app-visible teardown would depend on
  operation history. A cold rebuild has a different history from live, and class 4 demands insertion or tree
  order. Rejected for the sites that run app code.
- **Drop `Parts` for hash maps entirely** (force `BTreeMap`/`Vec` in `[Fresh]`). Simpler, but it makes caller
  keys need `Ord` for a keyed piece. `gui::hash::Map` gives the same reproducibility with no bound.
- **An iteration lint (`clippy::iter_over_hash_type` or a syn scan).** Partial (`for` loops only). See the guard
  above.
- **Seed from `gui::random` everywhere.** It would be replayable, but every map would read an engine-local seed
  at construction, and maps built before the engine exists (statics, caches) would have no world. It buys only
  HashDoS resistance, which no workload asks for yet. It is kept as the revisit path for one map.

## Revisit when

- A string-keyed engine map ingests untrusted text at scale, and a collision profile shows up in field data.
- Replay across targets (pointer width, endianness) is required.
- A field report requires a context drop order other than ascending type ID (O16).
- A new drain is added: it states its order under the ADR-0034 D280 rule, or review sends it back.
