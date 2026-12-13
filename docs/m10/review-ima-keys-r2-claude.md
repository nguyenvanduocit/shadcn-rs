# IMA-KEYS r2 verify (Claude): PASS

Reviewer: Claude subagent aa596a70d3ee1c455. The orchestrator saved this report because the reviewer is read-only.

F1, P1 and N2 are fixed. The kept tests exist and pass, plain and cold.

## (1) F1: FIXED

The reviewer recreated the r1 repro and ran it plain and with `GUI_COLD_CHECK=1`. Both modes now produce:

- **Unequal merge:** live equals cold in both orders: [10×40, 20×40] and [20×40, 10×40].
- **Retained edit, max-height 40 → height 40:** live gives (0,0) (0,20) (10,0), the same as the cold build.

The flex constants read definiteness through `In::block_definite()` (`reads.rs:93-96`). That call sets the DEFINITE bit, and the entry keeps the bit in its mask.

Kept tests:
- `keys::wrap_known_height` (`keys.rs:71`)
- `keys::retained_wrap` (`keys.rs:170`)
- `keys::generated_definiteness` (`keys.rs:175`)

## (2) P1: FIXED (reads are recorded by construction)

**How the input is reached**
- `In.raw` is private (`reads.rs:34-41`). The `compile_fail,E0616` doctest passes.
- Each masked field has a getter that sets its bit (`reads.rs:83-117`). Every helper that builds a value for a child or a measure goes through those getters.
- `run_own` wraps the input once (`mod.rs:2541-2542`) and keeps the mask (`mod.rs:2629`).
- Taffy reaches the raw input only through `In::taffy()`, which records every bit (`reads.rs:243-246`).

**Remaining raw reads**
These either rewrite the question before lookup, so the rewritten question is the one keyed, or work on store-built questions with parent-dependent parts applied outside the cache. All are sound:
- `intrinsic::resolve`
- `ratio::project_block_limit`
- root, `mod.rs:2782`
- fixed check, `mod.rs:2885`
- `typed::limits`
- the intrinsic store paths

`leaf.rs:72` is compiled for tests only.

The grid's extra MinContent entry over-records its reads. That costs efficiency only.

No path reads a caller's field without recording it.

## (3) N2: FIXED

- `compute_recording` calls `inputs.known()` first (`leaf.rs:94`), so HEIGHT is always recorded.
- `MeasureReads::filter` (`mod.rs:375-386`) gives the user callback neutral values for any height it did not declare.
- `keys::leaf_receives_only_declared_fields` passes.

## (4) Kept tests and mutations

| Suite | Plain | Cold |
|---|---|---|
| `typed_layout -- keys::` | 22/22 | 22/22 |
| `engine::retained::cache::tests` | 16/16 | — |

**Broken variants**
- `keys::corrupted_hits` (`keys.rs:293`) requires exactly one unequal merge on every schedule for each of: ForgetDefiniteness, IgnoreMask, ForgetLimit, CorruptMargin, CorruptThrough.
- DropAvailableHeight, DropLineHeight and KeyHeight are asserted in their own tests.

**Other checks**
- `engine::retained::cache::tests` covers all 128 getter subsets.
- The `reads::In` compile-fail doctest passes.

## Note

The reads over-record in places: a leaf always records HEIGHT, and the grid's extra entry records every bit. This is sound and costs only efficiency. `layout_bench` was not rerun this round; the handoff reports 145,005 misses.

## Verdict: PASS
