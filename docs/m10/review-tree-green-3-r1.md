You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library), uncommitted working tree. Read AGENTS.md first.

READ-ONLY, except one repro file `crates/gui/tests/poc_tg3_<you>.rs` (Claude may use `repro_`), deleted when done. No other edits, no git writes, no /tmp, filtered tests only. Prefix every cargo command with `SHADCN_RS_AGENT=TREE-GREEN-3`. Another engineer (APPEND-ALLOC) may be editing crates/gui/src/clip.rs, paint.rs or layout code at the same time: if the build breaks briefly, wait and retry.

EVIDENCE: an IMPORTANT finding needs file:line, a repro test in full, and its run output; otherwise PLAUSIBLE.

## Scope
Task TREE-GREEN-3: tests and measure harnesses red on HEAD, mostly stale expectations of accepted contracts.
Handoff with per-issue cause, fix and evidence: docs/m10/tree-green-3-handoff.md (read it first). Issues 1000, 997,
987, 988 (half; remainder filed as 1003), 986 (D379), 998 (D380), 684 (resolved by a run).

Files: crates/gui/src/interact.rs (tests), crates/gui/src/compositor/replay.rs (986 test), crates/gui/src/layout/mod.rs,
layout/write.rs, paint.rs (a cfg(test)-only `index_step` counter), crates/gui/src/layout/referee/frame_slot.rs,
crates/gui/tests/field_replay.rs + field_generated/cut-after-digest.log, crates/gui/tests/span_measure.rs,
docs/m10/measures.tsv (span_layers rows naming issue 844; the two D283 rows were approved by D381).

## Look for
- **A loosened test hiding a real bug.** For each changed expectation: is it the contract the named decision states
  (ADR-0046 publication lists for 1000; FIELD-ACCEPT/issue 844 setups for 987; D379/D380 for 986/998), or was it
  relaxed until it passed? In particular: 1000 still proves the first read's cost follows what changed, not the frame
  size? 987's two extra setups are rows that were always mounted (not a new remount — AGENTS.md forbids a remount that
  loses state)? Show a repro if a user-visible requirement the old assertion encoded is now broken.
- **The cfg(test) counter**: truly no work or behaviour change outside tests (check cfg gates, release builds)?
- **997**: the fixture is produced by the writer, and the check test would catch a hand edit?
- **986/998**: the always-on checks are deterministic and still catch the bug class each test was written for.

## Verdict
PASS or FAIL, then `[IMPORTANT|NIT|PLAUSIBLE] file:line — what — repro (run) — fix`.
