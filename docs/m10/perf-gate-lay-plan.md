# GATE-LAY: quiet re-measure of issue 146 (performance-dx-lead, 2026-11-30)

Issue 146 (docs/issues.tsv, owner M12). At GATE, on `17012c30` with 1-minute load 9.0 to 9.6 on 10 CPUs and builds
running at the same time, best-round p50 rose against B0 (`crates/shadcn/bench.baseline.json`, taken at `1010dd0a`):
tabs +88%, select +23%, command +125%. Instructions rose +49.8%, +26.4% and +106.2%. All three stayed under the 16 ms
steady budget. D121 asks for one quiet re-run in GATE-LAY, after LAY-OVERFLOW lands. This note fixes the method and
the verdict rule before anyone runs it.

## When

Run after LAY-OVERFLOW is committed, on that commit, with a clean tree for `crates/`. Use a release build only;
`bench.sh` builds it. Light scheme, so the run compares with B0.

## Quiet machine (stricter than the AGENTS.md floor, for this run)

GATE's run met "load below the CPU count" and was still too noisy to judge. For this re-measure:
- The 1-minute load must be **below 2.0** on this 10-CPU Mac, both at the start and at the end (`uptime`).
- No `cargo`, `rustc`, `clang` or `ld` process may be running (`pgrep -l 'cargo|rustc|clang|ld64'` is empty).
  Other agents are paused or idle.
- The machine is on AC power and is not under thermal pressure (`pmset -g therm` shows no warning).

If any check fails at the start, wait. If any check fails at the end, discard the run and do it again.
Record both `uptime` lines in the report.

## Pages and commands

The pages are tabs, select and command (the slice, issue 146). Add **badge** as a control, because the slice did not
touch it. Its B0 is 0.001 ms, 39,817 instructions and 1 allocation per frame.

```
crates/shadcn/bench.sh tabs select command badge          # run A: against B0 (the Darwin default)
crates/shadcn/bench.sh --prev tabs select command badge   # run B: against run A, to measure run-to-run noise
```

From `target/shadcn-bench/tabs+select+command+badge/bench.json`, record for each page and each run:
- `best_p50_ms`
- `steady_p95_ms`
- `best_instructions`
- `allocations`
- grade

Compare against B0. Judge by **instructions** first. They are retired instructions per process on macOS, so a core's
speed does not move them, and `bench.rs` already compares them with an 8% / 3,000 noise floor. The p50s are 1 to 8 µs,
where timer quantisation alone can double a value.

## What makes it a blocker for GATE-LAY

The re-measure blocks if any one of these holds:
1. **The budget is missed.** Any of the four pages FAILs on run A or run B. That means steady p95 is above 16 ms, the
   walk grows by more than 256 KiB, or a steady commit allocates past its cap.
2. **A deterministic count rose.** `allocations` per steady frame is above B0 on tabs, select or command. Under the
   2026-11-26 rule that is a count, so it blocks before RELEASE, unlike a timing.
3. **A quiet rise remains with no named payoff.** On both runs, `best_instructions` on a slice page is more than
   +20% above B0, and the badge control is within +20% of its B0. Together these show the cost came from the slice's
   code and not from the machine or the whole engine. It blocks unless performance-dx-lead names the payoff
   (for example K6 typed parts or the run-once bindings) and the cost is within budget margin. Steady p95 must then
   be at most 25% of 16 ms, that is 4 ms. The decision is recorded with `guard.py decide`. A rise with no named
   payoff goes back to the task that introduced it, which is found by bisecting the slice commits since `1010dd0a`
   with `--baseline=` files.

These outcomes do **not** block:
- All four pages are within +20% of B0 on instructions. Close issue 146 as noise from the loaded machine.
- The slice pages and badge rose together by more than 20%. That is an engine-wide or environmental shift, not the
  slice's. File it against the parked perf task under D114 and do not block GATE-LAY.
- A p50-only rise with instructions within noise. Timings are recorded, not gated, before RELEASE (D114).

## Out of scope here

There is no re-baseline of B0. Raising `bench.baseline.json` happens at RELEASE, on a quiet machine (D114). There is
no all-page bench and no stress run (D106).
