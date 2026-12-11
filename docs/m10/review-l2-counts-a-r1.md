You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library), uncommitted
working tree. Read AGENTS.md first.

READ-ONLY, except one repro file `crates/gui/tests/poc_l2a_<you>.rs` (Claude may use `repro_`), deleted when done;
for crate-private repros give the in-module test in full and mark it "not run: needs private API". No other edits, no
git writes, no /tmp, filtered tests only (never a whole crate). Prefix every cargo command with
`SHADCN_RS_AGENT=L2-COUNTS-A`. Another engineer (FIELD-OBS-OPS) edits crates/gui/tests/field_obs_measure.rs and
crates/gui/src/profile/ meanwhile; a brief build break there is not this task's.

EVIDENCE: an IMPORTANT finding needs file:line, a repro test in full, and its run output; otherwise PLAUSIBLE.

## Scope
Task L2-COUNTS-A (engine lane, layout cache): issue 91 (`width_reads_height` per sizing mode: a ratio leaf with a
length width reads no height in inherent size) and issue 92 (a both-sizes question at a known height on a node whose
width reads no height is answered from the width entry, without a run), decision D372 (docs/decisions.tsv; its gates
(1)-(5)). Brief + results: docs/m10/l2-counts-a-handoff.md (read it). Research: docs/research-2026-12-11-l2-counts-a.md.
Files: crates/gui/src/layout/engine/{cache.rs, mod.rs, cache_precision_tests.rs (new)}, crates/gui/tests/typed_layout.rs.

## Look for
- **A stale answer** (the main risk): any node where the new path returns a box a fresh run would not: a leaf whose
  width does depend on height (percent/calc width, min/max, padding/border, ratio with min-width, text wrap, an
  image), a typed container whose children read height, a zero/-0/NaN/inf height, a known height that is not the
  answer's height. Show unequal boxes against a cold rebuild.
- **91 flag in the wrong mode**: `Reads::at(mode)`: inherent vs content size; a CSS flex/grid parent probing content
  size of a ratio leaf must still see `content_width` true.
- **Referee independence** (class 11): the cold rebuild runs with `Precision::Off`; is `Precision` a testing-only
  switch that cannot leak into release behaviour or cold frames? Does the question generator judge against a truly
  fresh run?
- **Schedules**: `has` mirrors `get`, so batches plan the same work on the pool and one thread (class 4 order).
- D372 gate (5): x1.0043 instructions for no hit on the bench workload; is that cost acceptable vs the claim, and is
  the "before" (this tree with the path off) a fair baseline?
- Library code cannot panic, generic-edge rule, no unsafe.

## Verdict
PASS or FAIL, then `[IMPORTANT|NIT|PLAUSIBLE] file:line — what — repro (run) — fix`. Out-of-scope: one line each.
Put the full report in your final message.
