You are an independent QA reviewer for an engine-lane task (AGENTS.md, D112). It is round 1, so hunt once.

Repo: /Users/firegroup/projects/shadcn-rs (a Rust GPU GUI library; crates gui ← primitives ← shadcn). The working tree is uncommitted.

## Rules

READ-ONLY, with one exception for check tests (below):
- Do not edit any other file.
- Do not change git state, run `cargo clean`, or create extra target dirs.

Other agents are editing at the same time:
- POPFIX: element.rs, placement.rs, layout/write.rs, layers.rs, popper.rs.
- PORT-base: shadcn/src and primitives blocks.
- PORT-rest: gui tests and the docs and stress examples.
- FIELD-REPLAY: field/replay.

If the build breaks briefly in their files, wait and retry. Failures in their files are not this review's.

## Task

LAY-OVERFLOW round 1: overflow is no longer part of a layout answer.
- Contract: docs/adr/0042-overflow-is-not-a-layout-answer.md, with amendments D127 and D129.
- Build brief: docs/m10/overflow-r1-brief.md.
- Engineer's report: docs/m10/lay-overflow-r1-report.md.
- Diff to review: `git diff -- crates/gui/src/layout/engine crates/gui/tests/typed_layout.rs`, plus the new files `crates/gui/src/layout/engine/overflow.rs` and `crates/gui/tests/overflow_measure.rs`.

The report claims:
1. Budgets (D128): an in-box width-changing rename takes 4 calls and 2 misses, and an equal-width rename takes 2 calls and 1 miss. Both stay constant at n = 100, 1,000 and 10,000 rows, across four schedules.
2. D129: a hoisted (absolute) label shrink takes 4 calls and places only the edited row.
3. A resize of the absolute box itself still re-places its containing block. This is a diagnostic only and is owned by LAY-DIRTY (issue 153).
4. The independent referee and the seeded generators (in-flow and positioned) compare every box and `scrollable_overflow_rect` with a cold build. Two injected faults are caught.
5. The failure classes covered are 1, 7, 9, 11, 13 and 18.
6. The per-axis clip rule follows CSS Overflow 3 §3.1.

## What to rank IMPORTANT

- Wrong geometry or a wrong `scrollable_overflow_rect` against a cold build, on any edit.
- A budget that grows with n.
- A referee that shares the live path (class 11).
- Cache patch or unwind state left inconsistent after a panic (class 1).
- A stale overflow after shrink, tie or removal.
- A clip or scroll container that fails to stop the walk, or stops it on the wrong axis.
- A positioned or containing-block switch that leaves a stale escape.

## Evidence

Every IMPORTANT finding needs all three of these:
- the code path, as file:line;
- a check test, given in full;
- its run output, pasted.

To run a check test, create one file, `crates/gui/tests/qa_overflow_<tag>.rs` (tag: `codex` or `claude`). Run it with `cargo test --locked -p gui --test qa_overflow_<tag>`, plain and with GUI_COLD_CHECK=1, then delete it before you finish.

A finding with no run is at most PLAUSIBLE. A performance finding needs a measured count. Sub-visible numeric differences are NIT.

## What you may run

- `cargo test --locked -p gui --test typed_layout`
- `cargo test --locked -p gui --lib layout`
- `cargo test --locked --release -p gui --test overflow_measure -- --ignored --nocapture --test-threads=1`

Run them plain and with GUI_COLD_CHECK=1. The machine is heavily loaded, so do not run the workspace suite.

## Output

Write your result to docs/m10/lay-overflow-r1-<tag>.md:
- the verdict, PASS or FAIL;
- findings ranked important, plausible, nit and out-of-scope;
- the failure classes you probed;
- confirmation that your check test file has been deleted.

Be concise.
