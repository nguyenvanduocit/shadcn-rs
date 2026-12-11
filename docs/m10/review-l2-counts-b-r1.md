You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library), uncommitted
working tree. Read AGENTS.md first.

READ-ONLY, except one repro file `crates/gui/tests/poc_l2b_<you>.rs` (Claude may use `repro_`), deleted when done
(it must not stay in the tree: it breaks clippy for others); for crate-private repros give the in-module test in full
and mark it "not run: needs private API". No other edits, no git writes, no /tmp, filtered tests only (never a whole
crate). Prefix every cargo command with `SHADCN_RS_AGENT=L2-COUNTS-B`. Another engineer (FIELD-DELTA-MEASURE) edits
crates/gui-telemetry and crates/gui/src/profile meanwhile; a brief build break there is not this task's.

EVIDENCE: an IMPORTANT finding needs file:line, a repro test in full, and its run output; otherwise PLAUSIBLE.

## Scope
Task L2-COUNTS-B (engine lane, layout cache): issues 95 (a size answer is now kept with its margins: `cache::SizeAnswer`
= size, top/bottom margin sets, collapse-through; a hit hands them back; `verify`/`same_output` judge it whole), 96
(`Passes::record`/`answered` key by `counted(input)`: one key per height), 99 (closed with evidence: no repro).
Brief + results: docs/m10/l2-counts-b-handoff.md. Research: docs/research-2026-12-11-l2-counts-b.md. Files:
crates/gui/src/layout/engine/{cache.rs, mod.rs}, crates/gui/tests/typed_layout.rs (generator `blocks()`: blocks,
flow roots, fixed-column grids, margins), ADR-0014 "As built" bullet.

## Look for
- **A stale margin** (the main risk; Taffy drops these answers for a reason, cache.rs:320-330): a cached answer
  whose margins depend on something not in the cache key: the parent's collapse context (first/last child, a
  border/padding on the parent that stops collapsing, clearance, `display: flow-root`), the parent width for percent
  margins, floats, a sibling edit, writing mode. Show a box that differs from a cold rebuild after a live edit.
- **96**: does counting `AtMost(h)` and `Exact(h)` as one key ever hide a real second question (they can give
  different answers: AtMost lets content be smaller)? Could a bound now pass that should fault?
- **99's evidence**: is `accept()`'s positioned-box refusal (grid.rs:640) the only path to `place()` None?
- **Generator** (class 11): does `blocks()` keep old seeds' trees, and does the broken variant
  (`set_drop_margin_answers`) stay testing-only and per thread?
- Cost: +20 bytes per entry; x1.0045 instructions (before = this tree with SizeAnswer cut to size); fair?
- Library code cannot panic, no unsafe, generic-edge rule.

## Verdict
PASS or FAIL, then `[IMPORTANT|NIT|PLAUSIBLE] file:line — what — repro (run) — fix`. Full report in your final message.
