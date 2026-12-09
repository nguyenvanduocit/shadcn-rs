# Handoff: RANDOMSTATE-BAN (engine lane, cap 3)

**Canonical sources.**
- D280 in `docs/decisions.tsv`, tier 1.
- Design: `docs/m10/design-2026-12-09-randomstate-audit.md`, especially its "RANDOMSTATE-BAN" note.
- Prerequisite: RANDOMSTATE-AUDIT, landed in `52bf39ae`, which added `gui::hash::{Fixed, Map, Set}` and
  ordered the six order-observable drains plus the sites the round 2 re-audit found.

**Goal.**
- Every `HashMap`/`HashSet` in gui, primitives and shadcn uses a fixed hasher: `gui::hash::Map`/`Set`, or
  `crate::hash` inside gui. That covers source, tests, benches and examples.
- Iteration order is then reproducible for a given build and history.
- Each crate's `clippy.toml` then bans the random-state types with `disallowed-types`: std
  `collections::HashMap`/`HashSet` with `RandomState`, and the `foldhash` random-state aliases. The
  message names `gui::hash::Map`/`Set`, `BTreeMap` or `Vec`.

The size at the start was gui 74 files (465 mentions), primitives 13 (53), shadcn 12 (21).

**Order.** One crate at a time:
1. primitives
2. shadcn
3. gui

Each crate ends with its ban in place and clippy `-D warnings` green for it. That way, a half-finished
task still leaves whole crates done.

**Rules for the change.**
- Only change types and constructors: `HashMap::new()` becomes `Map::default()`, `with_capacity` becomes
  `with_capacity_and_hasher(n, Fixed::default())`, and so on.
- Don't change iteration logic. If a site now needs a defined order beyond a reproducible one, because app
  code runs or a fault is reported while iterating, it should already be in the RANDOMSTATE-AUDIT table.
  If you find one that isn't, fix it the same way (sort by an engine key or sequence) and add it to the
  table.
- Do not introduce `indexmap` or any new dependency.
- Public API: if a public signature names `std::collections::HashMap`, change it to `gui::hash::Map` and
  update `docs/api/*.txt`. List every such change in your report, because they are API changes.
- Cost: a fixed hasher is no slower than the random one. Confirm with
  `python3 tools/score.py --measure --only <harness>` for the slice harness and one gui harness, with
  counts unchanged.

**Tests.**
- Only the tests the migration forces to compile or change, filtered, plain and with `GUI_COLD_CHECK=1`.
- One test per crate showing the ban fires: a small compile-fail doctest, or a `clippy` run on a scratch
  test file that you delete afterwards.
- Finish with `tools/check.sh <claimed paths>`.

**Out of scope.** chatcn: a separate port-lane issue covers its migration and ban.

## Round 1 report

Primitives, shadcn and gui have the D280 ban enabled and passed all-target Clippy with
`-D warnings`. The migration removed 53 collection mentions in 13 primitives files,
20 in 11 shadcn files, and 458 in 71 gui files.

| Crate | Clippy ban proof |
| --- | --- |
| primitives | A temporary integration test rejected `HashMap` and `HashSet` through renamed imports and rejected `std::hash::RandomState`. |
| shadcn | A temporary integration test rejected fully qualified standard map, set and `hash_map::RandomState` constructors. |
| gui | A temporary integration test emitted eight D280 diagnostics, covering both standard collections, both standard `RandomState` paths and all four foldhash spellings. The standard map use came from a macro expansion. |

The probes were removed before the green Clippy runs. Gui has local lint expectations
for the two fixed aliases and the existing process entropy source in `gui::random::fresh`.
The public type of both `gui::layout::UiState::active` and `UiState::hovered` is now
`gui::hash::Set<NodeId>`. The regenerated API was checked against the updated
`docs/api/gui.txt` snapshot. Primitives and shadcn have no public API changes.

The audit gained O21. `LayoutTree::repair` now releases unreachable IDs and retained
extras by ascending `NodeId`. The seeded layout referee models shuffled orphan records
and checks the actual reuse order. Seed 0 reused slot 25 where the referee expected 28
before the sort. The full filtered generator passed plain and with `GUI_COLD_CHECK=1`
after the fix.

| Harness | Cases | Counts |
| --- | ---: | --- |
| `slice_measure` | 31 | All setup, unmount and binding counters matched. Totals were 0 setups, 160 unmounts, 3,246 bindings, 77,725 allocations and 41,310 frame allocations. The largest allocation increase was 197 to 205 in the five-tab kept-panel case. One frame allocation count fell from 140 to 139. |
| `overflow_measure` | 24 | All 117 recorded counters matched. Totals were 81 allocations, 63 layout calls, 33 misses, 132 scan visits and 12 overflow walks. |

Both scoreboard runs reported zero regressions and zero failed commands. They used
the tracked baseline without appending to the shared measurements file.
The final scoped `tools/check.sh` passed.

Three out-of-scope filtered failures reproduced plain and cold and remain filed in
`docs/issues.tsv`. The MessageScroller new-turn anchor lands at 2,240 px instead of
64 px in both the pre-migration and migrated binaries. The shown-geometry lint
flags `cancel_held_scroll` from LIST-COORDS and a stale `hand_gesture` allowlist entry
from FRAME-SLOT. The other filtered tests passed in both modes.

## Round 2 report

- Moved all ten file- and module-wide `disallowed_types` expectations to the imports, bindings, fields,
  aliases, functions, or static that use `RefCell`. The component lint now rejects broad `allow` and
  `expect` attributes, including under `cfg_attr`, across gui, primitives, and shadcn. The scoped
  `tools/check.sh` runs this guard. Failure class 14 documents shared-lint suppression.
- A temporary primitives probe with a file-wide expectation passed Clippy despite using a standard map.
  The new guard rejected the probe and the ten existing broad expectations. Moving the probe's expectation
  to the `RefCell` binding made Clippy reject the adjacent standard map.
- All three configurations now ban both foldhash `SeedableRandomState` types and
  `SharedSeed::global_random`. A gui probe produced both type diagnostics and the method diagnostic.
  Both temporary probes were removed.
- O22 orders `check_plan` diagnostics by ascending layer ID. The test changed two layers. The old
  comparison named layer 5 at seed 0. The fixed comparison named layer 4 at seeds 0 and 1.
- O21 now leaves actual retained extras behind. The layout generator checks their destructor order
  and the reuse order of both the node IDs and the extra slots.

All three crates passed all-target Clippy with `-D warnings`. The scope guard, GPU regression,
and layout generator passed plain and with `GUI_COLD_CHECK=1`. The final scoped
`tools/check.sh` passed after the concurrent telemetry API snapshot update landed in the shared tree.
