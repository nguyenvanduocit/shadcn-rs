You are an independent reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI; crates gui ← primitives ← shadcn), on branch m10-style with an uncommitted tree. A second reviewer from another model family reviews the same work in parallel; neither of you sees the other's report.

## STRICTLY READ-ONLY
- Do not edit or create files in the repo, and do not change git state.
- Do not delete anything under target/.
- Do NOT re-run the full verdict, the bench or the stress suite: they take tens of minutes and would disturb nothing useful.
- You may read files, read artifacts under /tmp/shadcn-verdict/ and /tmp/b0/, and run quick read-only commands.

## SCOPE
Task B0 records the baseline numbers that later tasks must not regress (docs/plan-2026-11-21.md, section "Sắp xếp lại ngày 2026-11-23", "Số đo gốc B0"). The deliverable is `docs/baseline-2026-11-24.md`.

Rank a finding IMPORTANT only if:
- a recorded number is wrong or unsupported by the artifacts;
- a command as written would not reproduce the measurement;
- something the plan's B0 list requires is missing;
- the baseline cannot actually serve as a regression gate.

A gate it cannot serve, for example: the plan says "per-demo score not below `floor.tsv`", but `crates/shadcn/verdict/floor.tsv` holds only one line per style. So decide whether the per-demo scores must be kept somewhere durable, given that `/tmp` is not durable.

Pre-existing product failures the baseline reveals are OUT-OF-SCOPE as product bugs, but check that they are recorded accurately.

## CLASS
Tag each finding with a class: systemic, architectural, long-term or minor.

## Claims by the measuring agent
1. **Verdict (vega, `crates/shadcn/verdict/run.sh`):**
   - 64/100 over 389 demos: 155 PASS, 45 WARN, 185 FAIL, plus 4 BETTER from `better.tsv`.
   - Reference: shadcn-vue `d1bf1b3a2d1a824b19f32d7253a28a43797b8253`, pinned in `verdict/fetch.sh`.
   - Per-demo results are in `/tmp/shadcn-verdict/vega/all/verdict.{txt,json}`.
   - The run exits 1 because `compare.mjs` found 6 message-scroller demos lower than the previous "all" run (dated 2026-11-22), for example VisibilityDemo 65.4 → 58.3. A re-run was deterministic.
2. **Docs bench (release, 85 pages, `crates/shadcn/bench.sh`):**
   - Steady p95: median 0.003 ms, worst spinner at 0.032 ms; 0 pages over 4 ms.
   - Script p95: median 11.1 ms, worst code-block at 70.3 ms; 22 pages over 16 ms.
   - 0 SLOWER compared with `bench.prev.json`.
3. **Stress (release `--run`, 19 scenes):**
   - `toasts` fails: costliest action allocates 2101 against a budget of 2100.
   - `shuffle` fails only in the full run: it keeps 77.6 KB per cycle against 64 KB, but 12.8 KB when run alone.
   - Both fail identically on a clean `git archive` of a3478f9.
   - `threads`: median 11.23 ms, worst 17.31 ms, 20/20.
4. **Build:**
   - Clean dev build of `cargo build -p shadcn --examples`: 48.5 s.
   - Clean release build: 101.6 s.
   - Incremental build after touching `layout/frame.rs`: 7.2 s.
   - Machine: M4, 10 cores, 16 GiB, rustc 1.102.0-nightly, external USB SSD.
5. **Binary:** docs release 59,033,336 B, stress 29,011,416 B.

## Look for
- Each number in the doc matches its artifact. Spot-check the verdict counts against `verdict.json`.
- Each command in the doc is exact and reproducible: the flags, the profile and the target dir.
- Whether the bench's steady p95 near zero makes it useless as a gate, and what the gate should be instead (script p95, instruction counts or allocations).
- Whether the doc says clearly that the baseline is red on stress (`toasts`, `shuffle`) and on the message-scroller drop, so later tasks do not get blamed for them.
- Whether the per-demo scores need to be committed (for example as a TSV under `crates/shadcn/verdict/`) so that the "not lower per demo" gate works across machines and reboots.

## Final answer
Give the verdict, PASS or FAIL. Then list the findings ranked important / nit / out-of-scope, each with its class, the file or artifact, and the concrete discrepancy. Be concise.

