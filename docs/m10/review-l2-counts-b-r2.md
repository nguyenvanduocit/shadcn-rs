# L2-COUNTS-B r2 verify (kept reviewers): PASS

## Codex: PASS
- B1 FIXED: `two_schedules_that_asked_one_height_in_two_kinds_are_told_apart` tells AtMost(10) from Exact(10) when both
  answer 10, for measures and min-content probes (cache.rs:511; typed_layout.rs:4690).
- Issue 96 still holds: in one trace, both kinds at one height count as one measure and fault "one run twice" (or
  "one height probed twice") under Bound::Below(3) (typed_layout.rs:4635).

## Claude: PASS
- B2 FIXED. Leftover wording NIT: cache.rs:676 "(its answer was not kept)" is untrue when two kinds were asked.
- B3 FIXED: blocks() only from seed 1,000,000 (`BLOCK_SEEDS`), so every older seed keeps its tree. Every kind still
  occurs, and the drop proof catches the broken variant on 14 block seeds.
- B4 ACCEPTED, changed approach: `width_at_known_height` (cache.rs:1070-1089) takes the shortcut only from an entry
  with zero margins and runs the node otherwise. Copying the stored margins would wrongly copy collapse-through from
  a height-0 leaf.
- Runs: typed_layout 19 named tests plain and cold; gui lib layout::engine 38/38 plain and cold; block,
  layout_measure_count and typed_elements green plain and cold.
