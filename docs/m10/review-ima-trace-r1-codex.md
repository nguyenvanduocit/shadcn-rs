# IMA-TRACE round 1 · Codex review

## IMPORTANT — R3 accepts a wrong width on a derived cache hit

The D372 path takes the width from a previous answer, supplies the requested height, and reports the incoming proposal as the source of the hit. R3 groups by that source key and compares cold answers within the group. It never compares the returned width with the cold width for the hit itself. See `cache.rs:1272`, `cache.rs:1330`, `trace.rs` in `Trace::observe`, and `tests/typed_layout/ima.rs` in `inspect`.

I enabled the existing `Precision::Broken` mutation and asked a tall text leaf containing “ab cd ef gh” for both sizes at max-content width, first with no known height, then at 20 px. The second caller consumes both dimensions. Output from `review_derived_hit`:

```text
h=None live Size { width: 21.0, height: 80.0 } cold Size { width: 21.0, height: 80.0 } ran true
h=Some(20.0) live Size { width: 21.0, height: 20.0 } cold Size { width: 84.0, height: 20.0 } ran false
R3 merges 0
```

The regression test should require R3 to flag the second answer with broken precision and accept it under normal precision. Comparing each delivered answer against the fields its caller consumes also handles a source entry populated in an earlier pass.

## IMPORTANT — The pass referee reports two distinct questions as a repeat

`trace.rs` calls `summary.record(&projected)` in `Trace::observe`. For ordinary measures, `cache.rs:627` groups runs by the engine's `Key::of`. That key omits the sizing mode, which the store distinguishes separately through `mode_of`. The detailed event includes the mode in `TraceKey`, but `check_passes` reads the summary. The referee import scan cannot see this dependency behind the summary.

I sent a text leaf two both-axis measures in one pass at available width 400, changing only `InherentSize` to `ContentSize`. Output from `review_observer_modes`:

```text
recorded distinct keys=true runs=[true, true] passes=Some("1 measures (one run twice), 0 layouts, 0 min-content questions: [B(<=400 x U) -> 20 ran 2x]")
```

Derive the pass verdict from observed requests using the referee's own question identity. Keep the selected store entry as evidence for investigating reuse. A regression should distinguish this pair and still flag a true repeated run.

## MINOR — The two over-bound fixtures lack an explicit tracking entry

The eight observations are two nodes across four schedules. Seed 1 hits a CSS row-wrap node and seed 1000000 a flow-root node. Both printed `bound=2 runs=6 intrinsic=4` on every schedule. These are real algorithm runs. Removing the four intrinsic-origin measures leaves two in each fixture. ADR-0055 assigns this class to IMA-INTRINSIC, but its card T-344 does not name either seed. The related #1027 on T-332 is already marked fixed under the previous gate. Record these fixtures on T-344 as acceptance evidence for the migration.

## Other checks

- **The 144 pairs.** I re-ran the seed families on four schedules and checked both events of every reported unequal pair. All were size probes, each pair included a horizontal request, and all 144 pairs delivered the cold value on every requested size axis. For both-axis requests I also checked resolved margins and collapse-through. Only 76 pairs differed solely in height across the full outputs. The full-output inequality count therefore does not establish 144 caller-visible sizing errors. This check is separate from the broken D372 result above.
- **Issue 1085.** On the deepest leaf, the measured triples of intrinsic runs, final-context measure runs, and layout runs were `[8,0,1]`, `[10,0,1]`, `[12,0,1]`, `[14,1,1]`, and `[16,1,1]` at depths 8, 12, 16, 20, and 24. The respective final widths were 104, 128, 152, 120, and 64 px. At depth 16 both final-context measures hit at 152. At depth 20 the first ran at 120 and five hit there. Depth 24 repeated that pattern at 64. The crossover adds a real final-width **run** for a measure already present at shallower depths. Each tree still uses one final width at that leaf. The data support keeping the recurring growth with #1085 on IMA-KEYS.
- **Issue 1086.** I injected one real request per node per 16 levels. The observer counted 95, 240, 475, and 1,213 requests. R5 returned positive per-node and marginal slopes of 0.013834 and 0.083705. Separately, for synthetic total work `d × (300 + d)` on `d` nodes, the D403 ratio was 1.03846, inside 1.05, while R5 returned marginal growth 2. The structural bound comes from D417. The R5 comparisons use zero up to floating-point epsilon.
- **Issue 1087.** I ran an unchanged second root pass at all five depths. Each root reported zero layouts. The epoch advances before the clean-root early return.
- **Production and variant evidence.** I inspected the instrumentation guards and the normal cache return paths. Ordinary release builds compile out trace storage, scope propagation, and observation. The recorded release benchmark shows 170,007 misses and 60,000 leaf measures on each schedule tested, sequential and parallel. I used the existing benchmark log. The recorded tests for all four requested R4 variants passed. Variant 3 exercises direct width projection, a different path from the derived hit above.

Reviewer command on macOS was `SHADCN_RS_AGENT=IMA-TRACE cargo test -p gui --test poc_ima_codex review_ -- --nocapture --test-threads=1`. All six diagnostic tests completed. I removed the temporary repro afterward.

FAIL
