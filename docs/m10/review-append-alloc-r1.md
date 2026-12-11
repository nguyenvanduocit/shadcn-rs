You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library), uncommitted
working tree. Read AGENTS.md first.

READ-ONLY, except one repro file `crates/gui/tests/poc_aa_<you>.rs` (Claude may use `repro_`), deleted when done; for
crate-private repros give the in-module test in full and mark it "not run: needs private API". No other edits, no
git writes, no /tmp, filtered tests only (never a whole crate). Prefix every cargo command with
`SHADCN_RS_AGENT=APPEND-ALLOC`. Another engineer (GPU-QUICK) edits crates/gui/src/gpu/ at the same time; if the
build breaks briefly, wait and retry; failures there are not this task's.

EVIDENCE: an IMPORTANT finding needs file:line, a repro test in full, and its run output; otherwise PLAUSIBLE.

## Scope
Task APPEND-ALLOC (engine lane, hit index): issues 1001 (append allocations grow with n through the hit-index
repack) and 1003 (frame_slot_measure frame allocation ceiling), decision D382. Brief + engineer results:
docs/m10/append-alloc-handoff.md (read it, results at the end). Research: docs/research-2026-12-11-append-alloc.md.
Files: crates/gui/src/clip.rs (Grouped::of sized buffers, Rtree one `nodes` buffer + `ends`, sort_unstable_by with
a unique-index tiebreak, HitSpace::build by value), crates/gui/src/clip/index_gen.rs (HIT-INDEX-GEN growth seeds +
a broken variant). `frame_slot_measure` at frame_slot.rs:1702 stays red on purpose: ceiling decision D383 is with
performance-dx-lead, not this review.

## Look for
- **Equality with a fresh build**: does the rewritten `Rtree::pack` produce the same tree as before for every
  input (ties in sort keys, NaN/inf/zero-size boxes, empty spaces, one box, exact multiples of the fan-out, the
  level boundaries in `ends`)? Is `sort_unstable_by` order truly total (class 4)? Show a hit that differs.
- **Hit correctness**: a point query or z-order answer that changed (topmost box, clipped spaces, nested spaces).
- **Allocation claim**: is "independent of n" real, or does a test measure something that hides growth
  (class 28: ratchet looser than the step)? Does any pre-sizing over-allocate badly (capacity from a wrong count)?
- **Referee independence** (class 11): the growth referee and the broken variant in index_gen.rs: does it read the
  live path, and would a subtler break (wrong level end, a box in the wrong space) pass?
- Library code cannot panic (indexing / slicing on `ends`), generic-edge rule, no unsafe.

## Verdict
PASS or FAIL, then `[IMPORTANT|NIT|PLAUSIBLE] file:line — what — repro (run) — fix`. Out-of-scope: one line each.
