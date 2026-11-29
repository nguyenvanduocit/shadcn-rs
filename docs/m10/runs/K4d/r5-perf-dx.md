# K4d/K4e round 5 performance disposition

D045 remains open for completion. The round 5 manifest can accompany a checkpoint marked **performance verification pending**. The budget protects gallery work per frame and the engine owns the zero-allocation gate. A new script failure, an instruction increase above tolerance, or any increase in measured frame allocations or bytes blocks performance acceptance.

The saved release run before the r3 gate has one successful JSON per page for 83 of the 85 B0 workloads. Every row has a whole-process instruction count. The two missing rows match the failures already logged by the pre-gate run and tracked in the issue ledger. `form_stepper` cannot find “Password” and the click on “Select a fruit” in `select` reaches no handler. The before log and progress note provide the settings and reported load range of 8–10. Confirm that the saved run met the strictly below 10 one-minute load threshold for the measurements used, along with its machine, release settings and 30-frame light workload. Its scope is the pre-r3 gate A/B. A claim about the entire joint wave from an earlier checkout needs a baseline from that earlier state. [Before log](../../k4d-bench/before.txt) · [Progress](../../k4d-progress.txt) · [Issue](../../../issues.tsv#L57) · [D045](../../../decisions.tsv#L46)

| Older r3 after sample | Instructions before → after | Allocation count and bytes, unchanged |
| --- | ---: | ---: |
| badge | 56,662 → 58,654 | 8 / 1,228 |
| button | 110,714 → 114,240 | 18 / 1,824 |
| card | 56,864 → 58,923 | 9 / 1,120 |
| popover | 56,948 → 58,887 | 8 / 1,640 |

All four instruction increases are within 8% of baseline plus 3,000 instructions. Take fresh after results for all 85 pages against the integrated round 5 source and prerequisites. The four older samples establish historical deltas only. [Checkpoint manifest](r5-checkpoint.md)

## Quiet-machine comparison

After workspace tests and other jobs finish, build once in the existing checkout and `target/`. Let the machine settle after building. Record the integrated source checkpoint, machine, toolchain, release settings, and one-minute load before and throughout the run. Pause for competing work or load at or above 10 on the original 10-CPU host. Use one fresh process per page to match the saved run. A multi-page invocation shares process warm-up and aborts on the first script error before writing its JSON. Use the existing comparator through `--baseline`, which is the explicit-file equivalent of the wrapper's `--prev`.

```bash
CARGO_TARGET_DIR="$PWD/target" cargo build --release --locked -p shadcn --example docs || exit 1
mkdir -p "$PWD/target/shadcn-bench" || exit 1
run=$(mktemp -d "$PWD/target/shadcn-bench/k4d-k4e-r5.XXXXXX") || exit 1
before="$PWD/docs/m10/k4d-bench"

# Start this loop only in the quiet window. Monitor load throughout.
for file in "$before"/before-*.json; do
  page=${file##*/before-}
  page=${page%.json}
  (
    "$PWD/target/release/examples/docs" --bench "$page" --frames=30 --budget=16 \
      --baseline="$file" --json="$run/$page.json"
    printf 'exit=%s\n' "$?"
  ) >"$run/$page.log" 2>&1
done
for page in form_stepper select; do
  (
    "$PWD/target/release/examples/docs" --bench "$page" --frames=30 --budget=16 \
      --json="$run/$page.json"
    printf 'exit=%s\n' "$?"
  ) >"$run/$page.log" 2>&1
done
```

Run the snippet in Bash without errexit and use the recorded exit status in each log. Check the workload names against B0 for inventory only. For the 83 pairs require one matching PASS row on each side, exit 0, no SLOWER, instruction counts on both sides, instruction delta at most `0.08 × before + 3000`, and allocation count and bytes each at most the before value. Use the saved before JSONs for these comparisons. If their quiet-run provenance cannot be confirmed, repeat the before measurements from a verified pre-gate executable on the same host or coordinate a sequential pre-gate build in the existing checkout once the live work is safely checkpointed. Preserve the current integrated source and respect the shared checkout claims.

Run both missing workloads independently and preserve their outcomes. A matching failure establishes that the symptom predates the r3 gate and leaves its performance unknown. A pass after produces an after-only number. A different failure needs triage. The original 85-page gate requires valid pairs for these workloads, which means making the workloads runnable on both sides with equivalent inputs and rerunning them. An explicit budget decision would be needed to accept 83 paired workloads with two tracked exceptions. Keep the existing issue open until addressed.

## Remaining D045 evidence

- Record comparable quiet release `effect_run_timing` numbers for both fan-out and batched effects using `CARGO_TARGET_DIR="$PWD/target" cargo test --release --locked -p gui --lib reactive::tests::effect_run_timing -- --exact --ignored --nocapture --test-threads=1`. Run the same test on a verified pre-gate test executable or a coordinated sequential pre-gate build. The saved fan-out ranges (211–222 before and 176–258 ns/run after) and batched ranges (262–353 before and 249–381 ns/run after) were collected alongside other builds. They are historical context and leave the quiet timing comparison open. [Progress](../../k4d-progress.txt)
- Confirm the zero-allocation proof on the integrated tree against the exact D045 workload. The current test measures isolated warmed `call_out` calls and queue polls with held work. D045 also requires a measured real steady frame exercising each site with nothing frozen or pending, including the owned Answer path with empty held lists, and a deliberate allocation that trips the assertion. Supply that coverage or record a budget decision accepting the narrower test and its limits. Carry the class-13 pending-walk and component-lint results with the final evidence. [Gate test](../../../../crates/gui/tests/k4d_gate.rs#L639) · [D045](../../../decisions.tsv#L46)
