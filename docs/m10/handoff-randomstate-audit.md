# Handoff: RANDOMSTATE-AUDIT (issue 138), engine lane

**Canonical: decision D280 and `docs/m10/design-2026-12-09-randomstate-audit.md`.** Where this brief and the
design differ, the design wins. Related: ADR-0034 (amended with a D280 section: drain order never comes from a
hasher), failure class 4 (example added), ADR-0028.

Note for the engineering-manager: the ledger title asks only for "deterministic drain order for caller-owned
maps". D280 is wider in one way and narrower in another. It adds a fixed hasher (`gui::hash`) as the engine-wide
backstop, and it fixes the order at six engine drains (O1-O5, O8). It does **not** sort caller keys: the order
comes from sequence numbers the engine already holds. The mechanical migration of every remaining `HashMap` and
the clippy ban are a separate follow-up task (RANDOMSTATE-BAN, below), so this task's claims stay small.

## Problem

Several check drains and one user callback walk hash maps whose seed changes per process (std `RandomState`) or
per instance (`foldhash::HashMap`, `foldhash-0.2.0/src/seed.rs:22-70`). The walks are `reactive/runtime.rs:3674-3695`,
`component.rs:1048-1062`, `holder.rs:880-895` and `:1162-1192`, `engine.rs:2134-2156`, and `engine.rs:1616-1661`.
App destructors, the first fault (ADR-0034 S2) and the order of `Keyed::retain` predicate calls change from run to
run, so a field log cannot replay them.

## What to build (in order)

1. **Red tests first.** Write these and show that each one fails on HEAD:
   - `fresh_map_teardown_is_the_same_under_two_hash_seeds` (engine.rs tests): the issue repro, through O6. On HEAD,
     compare two engines in one process, because no seed hook exists yet.
   - One two-seed test per tier-2 site, named for its site, with 64 entries inserted in a seeded shuffled order.
     Each observable log must equal the model order and be equal across seeds A and B:
     - O1 `check_drain_drops_reactive_cleanups_in_reverse_first_write_order`;
     - O2 `check_drain_drops_component_instances_in_reverse_first_log_order`;
     - O3 `keyed_retain_asks_in_issue_order`;
     - O4 `keyed_keys_drop_in_reverse_issue_order` (both live scope end and check drain);
     - O5 `fork_map_drain_splits_values_in_key_order`;
     - O8 `access_tree_mismatch_names_the_lowest_node`.
   - The failure-class tests in the design table: classes 1, 2, 3, 11, 13 and 14. The class-14 probes are run and
     deleted. Record their output in the round report.
   - Until `with_hash_seed` exists, the red run uses two engines in one process. Once it lands, switch the tests to
     it.
2. **`gui::hash`** (`crates/gui/src/hash.rs`, `pub mod hash` in `lib.rs`):
   - `Fixed` wraps `foldhash::fast::FixedState` with a constant seed (Bevy's pattern,
     `references/bevy/crates/bevy_platform/src/hash.rs:12-31`).
   - `pub type Map<K, V> = HashMap<K, V, Fixed>` and `pub type Set<K> = HashSet<K, Fixed>`.
   - `Default` reads the seed once per map. Under `cfg(any(test, feature = "testing"))` it reads
     `gui::testing::hash_seed()` (an `engine_local!` `[Shared]` cell defaulting to the constant), and
     `gui::testing::with_hash_seed(seed, f)` sets it.
   - Module docs state the contract, including that an app's own std maps are outside it (design, "Caller-owned
     maps").
3. **Tier-2 drains** (design table):
   - **O1:** walk by first-log index, reverse. Fork nodes go first, in reverse creation order.
   - **O2:** record the first-log sequence per slot and drain in reverse.
   - **O3:** sort `held` by `generation` before `keep`, and drop `gone` in reverse generation order.
   - **O4:** `Layered` take-apart and live memo drop: sort entries by generation descending, one box or drop
     each, only when `needs_drop::<K>()`. Delete `map_apart` once it has no caller.
   - **O5:** `ForkKey: Ord`. Drain overlay entries by ascending key, then `displaced` in push order.
   - **O8:** compare in ascending `NodeId` order.
4. **Caller maps (O6):**
   - `Parts` for `HashMap`/`HashSet` is implemented only for `S = gui::hash::Fixed`.
   - Add `#[diagnostic::on_unimplemented(message = "..", note = "use gui::hash::Map, BTreeMap or Vec (D280)")]` on
     `Parts`.
   - Move the callers this breaks to `gui::hash`: `primitives/src/number_format.rs:226`, `progress.rs:40`,
     `context.rs:43` and `gui/src/engine/disposal_cost.rs:40-41`.
   - Turn `crates/gui/tests/fork_owns_only_its_own.rs:50` (`AppHasher`) into a compile-fail doctest on `Parts`.
   - Context (O7, `component.rs:589`) becomes `gui::hash::Map`.
5. **Generator.** Extend V3 `generated_checks_end_as_the_decisions_say` (`crates/gui/src/engine/verify.rs:408`;
   `expect` `:256`, `run` `:334`, `kind` `:390`) with the step kinds from the design ("Tests" 1). Run every sequence
   under two hash seeds. Use 64 seeds. Show that broken variants (a)-(d) are caught, then remove them.
6. **Cost.**
   - Run `engine/disposal_cost.rs` before and after on a quiet machine. Record the numbers in the round report;
     they are not gated (D114).
   - Send the `Keyed::retain` numbers for 10^4 keys to the performance-dx-lead.
   - Update the `docs/api/gui.txt` snapshot.

## Acceptance

- Every red test above passes plain and with `GUI_COLD_CHECK=1`, under both hash seeds.
- V3 with the new steps passes for 64 seeds, and each broken variant (a)-(d) is shown caught.
- The `[Fresh]` std-`RandomState` doctest fails to compile with the D280 message.
- `tools/check.sh <claimed paths>` passes. `score.py --measure` shows no REGRESS. The test count does not drop.

## Rules

- Minimal testing (D238): filter every test command to the tests you wrote or changed, plain and cold. Run no
  crate or workspace suite.
- Engine lane: cap 3. Codex and Claude review. Round 1 hunts; later rounds only verify.
- Do not sort or compare a caller's key (`K: Ord`), and do not add `indexmap` or another hashing crate. D280
  rejected both. If a drain has no engine sequence to sort by, stop and ask the architect.
- Do not migrate other `HashMap` sites in this task, beyond what step 4 breaks. That is RANDOMSTATE-BAN.
- If a test outside your new ones changes outcome because a map's order changed, it is a class-4 finding. File it
  with `guard.py issue` and tell the architect. Do not patch around it.

## Claims (suggested)

- `crates/gui/src/hash.rs` (new), `crates/gui/src/lib.rs` (the `pub mod hash` line), `crates/gui/src/testing.rs`
  (`hash_seed`, `with_hash_seed`)
- `crates/gui/src/engine.rs`, `crates/gui/src/engine/verify.rs`, `crates/gui/src/engine/disposal_cost.rs`
- `crates/gui/src/holder.rs`
- `crates/gui/src/reactive/runtime.rs` (only `ColdLog` and `drain_cold`)
- `crates/gui/src/component.rs` (only the `Context` alias, `ColdLog.logged` and `drain_cold`)
- `crates/gui/src/access.rs` (only the whole-tree comparison)
- `crates/primitives/src/number_format.rs`, `crates/primitives/src/progress.rs`, `crates/primitives/src/context.rs`
- `crates/gui/tests/fork_owns_only_its_own.rs`, `docs/api/gui.txt`

## Follow-up (for the engineering-manager to file)

- **RANDOMSTATE-BAN** (mechanical; after this task lands; one crate at a time to limit claim overlap):
  - Replace every remaining `std::collections::HashMap`/`HashSet` and `foldhash::HashMap`/`HashSet` in `gui`,
    `primitives` and `shadcn` (src and tests; about 700 mentions in about 100 files) with `gui::hash::{Map, Set}`.
  - Add the D280 `disallowed-types` entries to the three `clippy.toml` files, keeping `primitives` and `shadcn`
    identical.
  - Add the `component_lints.rs` test that the entries are present.
  - Any outcome that changes is a class-4 finding for the architect.
- **chatcn** (port lane, `guard.py issue`): the same migration and ban for `crates/chatcn` (about 200 mentions),
  done by the chatcn batches when they next touch each file.

## Round 1 report

### Changes

- Added `gui::hash::{Fixed, Map, Set}`. Tests set the per-thread seed before constructing tables.
  The hook reads already initialized configuration quietly so constructing a table in a piece's
  initializer preserves ADR-0034 S8.
- The reactive and component drains use their undo logs in reverse first-write order. The reactive
  drain empties fork-created nodes first, newest first. Keyed teardown follows descending issue
  generation across the base, layer and overlay. Retain calls predicates in issue order and takes
  refused identities out in reverse. A removal computes its lower-layer membership after any
  fold so re-entry can remove and reissue a key at the 64-entry boundary.
- ForkMap drains ascending engine keys, then displaced values in push order. The access check
  compares ascending node IDs. Contexts use the fixed map. `Parts` accepts fixed maps and sets
  and gives a D280 diagnostic for standard and app-hasher maps.
- The extra production caller was `crates/gui/src/component/control.rs` (`REPORTED`). The other
  caller conversions were `engine/disposal_cost.rs` and primitives `context.rs`,
  `number_format.rs` and `progress.rs`. Added fixtures in `access/tests.rs` and `component/tests.rs`,
  adapted `gui/tests/fork_owns_only_its_own.rs`, and updated `docs/api/gui.txt`.

### Verification

The D280 design note's peer section supplies the Bevy, Leptos and Vue research. Eleven focused
cases went red before production edits. The class coverage was:

| Class | Evidence |
|---|---|
| 1 | Reactive, instance, Keyed check and ForkMap fixtures each isolate two failing drops and verify the first and later fault messages plus exactly-once drops. |
| 2, 3 | Retain reads the memo and writes a signal through its predicate, preserves a reissued identity, and survives disposal of its owner during the predicate. |
| 4 | Each defined drain or predicate fixture uses 64 shuffled insertions. Expected order comes from the insertion history or engine key; repeated O6 replays compare the same seed and validate ownership under both seeds. |
| 11 | The unordered reactive drain, bucket-order retain and unsorted ForkMap each failed their matching fixture. Per-instance seeding failed same-seed Fresh replay when consecutive checks ran on one thread. The variants were removed. |
| 13 | The 10,000-key all-keep retain fixture went from 13 allocations to one snapshot allocation. |
| 14 | A temporary Clippy config flagged 16 spellings across direct, imported, relative, module-qualified, macro-expanded and foldhash maps and sets and the std/foldhash random hashers. Fixed aliases passed a separate positive probe. Both probes were removed. |

V3 generates 64 transition sequences at table seeds `0x51ed` and `0xd280_0000_ffff`, with the first replayed a second
time. Its model compares the ordered drop, predicate and fault logs, plus the independent Fresh
membership and replay logs. Thirteen focused unit tests, two integration tests and two compile-fail
doctests passed both plain and with `GUI_COLD_CHECK=1`. A separate compile probe produced `E0277`
with the D280 alternatives for the std map, std set and caller-hasher map.

### Measurements

`score.py --measure --only slice_measure` returned 26 cases and zero regressions before and after.
The shared harness includes 23 select and command cases and three tab cases. All setup, unmount,
binding and select read counts were identical. Command filtering at 1,000 and 10,000 items reported
`0 / 78 / 118` and `0 / 78 / 115` for setups, unmounts and bindings. Select opens reported
`0 / 0 / 3`, with `0 / 0 / 9` on the measured first aligned opens. Select closes at 1,000 and
10,000 items reported `0 / 1 / 3`, and aligned closes reported `0 / 0 / 3`. Individual select
and command allocation counts moved by at most four, with frame allocations moving by at most one.
The measured rows are labeled in `docs/m10/measures.tsv`.

The optimized million-entry map teardown benchmark preserved allocations at 1 for strings and
1,000,021 for boxed caller values. The baseline check times were 15.24 ns and 33.74 ns per entry,
respectively. Post-change runs reported 17.33/41.15, 18.48/36.59 and 28.05/57.59 ns per entry.
The plain-drop controls varied too. Filed D114 timing follow-up issue 764 under RELEASE.

The scoped `tools/check.sh` exited 0, including Clippy for GUI and primitives, workspace type
checking, public API snapshots, motion checks, doctests, the generic-edge scan and the scoreboard.
Issue 138 is recorded as fixed. The implementation is uncommitted for Round 1 review.

## Round 2 report

### Changes and scope

- `ForkSlab` shadows drain by slot and generation. Selector sweeps, explicit release and
  last-table teardown keep the key alongside its flag and order the pair by the arena slot.
- `Keyed::retain` sorts borrowed entries before cloning and invokes the predicate after
  releasing the read borrow. Removals take caller keys out in reverse issue order and drop
  them after the write borrow ends. A live memo owns one table. Its check overlay masks
  removed live entries by their engine generation and owns newly issued keys. This removes
  the 64-entry fold, its rehashes and its tombstone key replacement. Check creation still
  shares the live table in O(1). The one-table shape is private.
- Initial clip assertions and row-role diagnostics use ascending engine IDs. The re-audit
  also covered last-owner drops of live ForkMaps and context tables, tree propagation and
  indexes, tab bounds, select option positions, the leaving-row index, and chunk state and
  kind teardown. The design audit table names the ordering rule at each site.
- Additional production paths under the standing permission were `crates/gui/src/chunk/runtime.rs`,
  `crates/primitives/src/tabs.rs` and `crates/primitives/src/select.rs`. The re-audit also
  extended the existing `crates/gui/src/component/control.rs` claim to the leaving-key
  index. It shares keys on cold copies, with an `Rc` allocation only when an exit is indexed.
  Changed test files include `crates/gui/src/reactive/selector_tests.rs` and
  `crates/gui/src/gpu/tests.rs`. Updated the `gui` and `primitives` API snapshots.
- The optional hasher newtype remains a separate API decision. Preserving foldhash's
  fast paths would require forwarding its specialized `Hasher` methods.

### Evidence

- The red fixtures caught unordered shadows and key clones, stale key tags after reissue,
  and selector sweeps in bucket order. The old fold re-entered a mutably borrowed memo
  from a destructor and aborted on a second panic during unwind. The fixed fixture
  verifies that every rejected key sees the final length, even with a panicking drop.
- Six further broken variants failed their checks for clip fault order, row fault order,
  live ForkMap drop, context drop, tree index drop and tree propagation. Removed the variants.
- V3 again generates 300 sequences, each at two table seeds, with one same-seed replay.
  It covers a 96-key live memo, check reissue after masking, selector sweep and release,
  and ForkSlab shadows. The inherited memo crosses the old fold boundary without a merge.
- The final focused runs passed 13 GUI and four primitives tests per mode, plain and
  with `GUI_COLD_CHECK=1`. An earlier pass also covered the existing focused Keyed tests.
- The 10,000-key teardown uses one reserved vector. The retain snapshot uses two reserved
  buffers so the ordered borrowed entries and the owned snapshot each have the required lifetime.
  Earlier owned clones survive until the memo borrow is released if a later clone panics.

### Measurements

The slice harness reported 31 cases and zero regressions. All common setup, unmount,
binding and select-read counts matched. At 10,000 items, first aligned select open
at row 0 went from 30.33M instructions before Round 1 to 35.90M in Round 1 and 30.00M
after the expanded Round 2 audit. Command filtering went from 57.66M to 57.88M to
57.59M instructions. A repeat on the final code measured 29.88M and 57.76M,
respectively. The removed fold was extra rehash and table work every 64
entries. The slice measurements show the instruction increase went away after the
Round 2 changes. First-open setups, unmounts, bindings and allocations stayed at
0, 0, 9 and 3,391, respectively.

### Final check

`tools/check.sh` passed on the claimed paths, including workspace type checking,
formatting, the generic-edge scan, Clippy, the API snapshots, doctests and the
scoreboard ratchets. Issue 138 is fixed. The work remains uncommitted.
