# IMA-KEYS r2 · Codex verification

**PASS. All five r1 IMPORTANT findings are FIXED.** I verified the original cases and D441 on macOS with `SHADCN_RS_AGENT=IMA-KEYS`. D440 assigns the over-bound counts to IMA-EDGE. They are informational here.

## Reruns and kept tests

I reran the nine repros from [my r1 review](review-ima-keys-r1-codex.md) across all four combinations of parallel and reverse. Plain and `GUI_COLD_CHECK=1` produced identical output. The retained edits compare with a newly built tree. The direct probes compare with uncached answers, and the margin mutation calls the actual R3 referee.

| r1 IMPORTANT | Plain output | Cold output | Kept regression in `crates/gui/tests/typed_layout/keys.rs` and r1 failure |
| --- | --- | --- | --- |
| 1 · Flex definiteness **FIXED** | `retained_root` 20 → 10, fresh 10. `basis` and `basis_layout` baseline 20 → 50, fresh 50. `wrap_layout` second box (40, 0, 40, 20), equal to fresh. | Height 10, baselines 50 and 50, second box (40, 0, 40, 20). | `retained_root` L165 rejects stale height 20. `basis_measure_and_layout` L50 and `wrap_layout` L59 reject the r1 baseline 20 and box (0, 20, 80, 20). `generated_definiteness` L175 exercises both directions. |
| 2 · Inline forwarding **FIXED** | `inline_limit` 10 → 40, both ran and matched fresh. `retained_inline` 60 → 90, fresh 90. | 10 → 40, both ran. 60 → 90, fresh 90. | `inline_limit` L216 and `retained_inline` L196 catch the r1 child heights stuck at 10 and 60. |
| 3 · D397 margin identity **FIXED** | `margin_cells` top 0 → 10 at 80 × 100. `same_measure=false repeated=false fault=None`. | Top 0 → 10. `same_measure=false repeated=false fault=None`. | `margin_cells` L245 covers all four collapse modes. The first two alone gave `repeated=true` and a repeat fault on r1. |
| 4 · R3 margin comparison **FIXED** | `margin_oracle` copied the first answer and source into the second hit. `merges=1`. | Copied hit `merges=1`. | `margin_oracle` L265 requires one unequal merge. R1 reported zero. |
| 5 · D418 exact B **FIXED** | `after_layout` placement, exact B, open B gave `ran=[true,false,true]`, heights [50, 50, 20]. | `ran=[true,false,true]`, heights [50, 50, 20]. | `after_layout` L284 requires zero extra measures for exact B and one for open B. R1 ran the exact B. |

I checked each kept assertion against my recorded r1 failures. The [engineer's r2 handoff](ima-keys-handoff.md#red--green) records the pre-fix run of the first 20 key tests with 12 failures and 8 passes in each mode. R1 was uncommitted, so I used those records for the historical run and reran my own repros on r2.

## D441 mechanism

Engine paths are relative to `crates/gui/src/layout/engine/`.

- **Input access.** `mod.rs:2541–2629` wraps the incoming proposal in `In` with a fresh `Cell<Reads>` before dispatch and saves its bits afterward. `reads.rs:34–113` keeps the raw field private and records each of the seven masked fields at its getter. The filtered doctest at `reads.rs:27` passed with the intended ``error[E0616]: field `raw` of struct `In` is private``. The Taffy adapter at `reads.rs:243–246` marks all bits before returning the proposal. `mod.rs:375–388` filters undeclared callback inputs.
- **Forwarding.** `stack.rs:328,693` and `flex.rs:277,444` use the recording definiteness getter. `inline.rs:94–98` reads `input.available_height()` even with a known paragraph height. The child probes and placement receive that value at lines 273 and 314. Omitting the bit produced a stale hit in the direct inline case.
- **One comparison.** `cache.rs:97–167,1329–1425` stores each run's read bits and masks both identities with the producing entry's bits. Lookup checks placement first. `stack.rs:639–642` and `cache.rs:1287–1292` use the same comparison for retained placements. `trace.rs:252–264` passes the masked identity to D397, and `cache.rs:587–616` keeps it, including both margin flags. `block.rs:396` records them.
- **Complete B answers.** `trace.rs:273–282` preserves both margin sets and collapse-through. `crates/gui/tests/typed_layout/ima.rs:125–165` compares them to a fresh answer. I checked that each margin mutation changed only its intended field.

## Mutation and benchmark output

The ordinary controls had zero unequal merges. I separately asserted zero under each mutation to verify that the tests actually go red. Each second request was a hit. The kept `corrupted_hits` test at `keys.rs:293` requires one detected merge for each variant.

| Mutation | Injection site | Unequal merges across four schedules, plain and cold |
| --- | --- | --- |
| `ForgetDefiniteness`, `ForgetLimit` | `reads.rs:54–78` suppresses the getter bit | [1, 1, 1, 1] each |
| `CorruptMargin`, `CorruptThrough` | `mod.rs:3182–3187` stores a +5/−5 top set with unchanged total, or flips only through | [1, 1, 1, 1] each |
| `IgnoreMask` | `cache.rs:1357–1363` clears the entry mask during lookup | [1, 1, 1, 1] |

I ran the first two commands plain and with `GUI_COLD_CHECK=1`. The first gave **10 passed, 0 failed, 5 ignored** in each mode. The second ran those five deliberate failures separately and gave **0 passed, 5 failed** with exit 101 in each mode. The doctest gave **1 passed**. I removed `crates/gui/tests/poc_ima_keys_codex.rs` afterward.

```sh
export SHADCN_RS_AGENT=IMA-KEYS
cargo test --locked -p gui --features testing --test poc_ima_keys_codex -- --nocapture --test-threads=1
cargo test --locked -p gui --features testing --test poc_ima_keys_codex -- --nocapture --test-threads=1 --ignored red_
cargo test --locked -p gui --features testing --doc -- 'reads::In' --nocapture
```

**Benchmark PASS at the limit.** I ran the existing IMA-KEYS release binary from `$(tools/bin/target-dir)/release/examples/layout_bench` with `5000 measure`. The benchmark and engine sources predated that binary. One-minute load was 4.36 on 10 CPUs.

| Pool | Sequential misses | Parallel misses | Leaf measures per run |
| --- | ---: | ---: | ---: |
| Default, 7 threads | 145,005 | 145,005 | 60,000 |
| `GUI_LAYOUT_THREADS=1` | 145,005 | 145,005 | 60,000 |
