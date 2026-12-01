# FIELD-GATE round 1: review brief (engine lane, cap 3, narrow)

## Read first

- D147 in `docs/decisions.tsv`;
- issue 222 in `docs/issues.tsv`;
- `docs/m10/field-gate-r1-report.md`.

## The change

`git diff crates/gui/src/field/replay.rs` adds a gate to `published()`: replay origins are published only when `crate::engine::field_world_is_live()` is true. It also adds the test `cold_phase_preserves_live_replay_progress`.

## Check

1. Does every writer of replay progress or origins go through `published()`? Name any path that reaches `PUBLISHER` without it.
2. Can a live frame see `field_world_is_live() == false` and so lose its progress or origins? Cover a fork, a cold frame, nested worlds and a panic inside a cold frame.
3. Does the test fail without the gate? Remove the gate in your head, or in a PoC file only. Do not edit source.
4. Does a cold or forked frame still read what it legitimately needs from `published()`, or does the gate return `None` to a reader that needs `Some`?

## Rules

- Read-only.
- PoC files go in `crates/gui/tests/poc_<tag>.rs` (Codex) or `crates/gui/tests/repro_<tag>.rs` (Claude). Delete them before you reply.
- Run plain and with `GUI_COLD_CHECK=1`: `cargo test --locked -p gui --lib field`.
- An IMPORTANT finding needs a code path and a repro that was run.
- Verdict: PASS, or FAIL with the findings.
