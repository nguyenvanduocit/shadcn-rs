# IMA-TRACE r2 — Claude verify (saved by the orchestrator)

**Verdict: PASS.** Every round-1 finding is FIXED.

| Finding | Result | Evidence |
|---|---|---|
| I1 | FIXED | With precision on, there are 0 merges. With precision broken, the derived hit returns 21 where cold returns 84, and R3 reports 1 merge, naming the entry that actually answered. |
| I2 | FIXED | Two Horizontal probes at heights 100 and 200 produce 0 merges. |
| M3 | FIXED | The lint now bans Key, TraceKey, Passes, Stats, Asks, Count, Counters, key, ROOT_FINITE_CEILING and check_passes*. `ima.rs` no longer reads `q.key`. |
| M2 | FIXED | A one-off +1/+2/+3/+5 now passes. Real growth still fails: slope 0.126 for `30 + d/16` and 0.052 for `100 + log2 d`. A constant gives 0. |
| M4 | FIXED | The note on the M2 branch is present. `inline.rs:44, :56` pass `intrinsic_run` down as `intrinsic_parent`. |

## Sanity check: the 144 → 0 drop is not caused by R3 comparing too little

| Injected change | Expected | R3 result |
|---|---|---|
| `TraceVariant::DropWidth` on a Horizontal probe (1 vs 50) | caught | 1 merge |
| Run width set to 51 | caught | 1 merge |
| Height set to 999 on a Horizontal question | not caught (height is not asked) | 0 merges |
| Hit width set to 49 | caught | 1 merge |

The seeded report gives `[8, 36, 904, 0]`, which matches the handoff.
