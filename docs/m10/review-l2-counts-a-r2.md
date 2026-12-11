# L2-COUNTS-A r2 verify (kept reviewers): PASS

## Codex: PASS
- L1 FIXED: row and stack return 16_000_001.0, matching the cold rebuild; kept test
  `an_exact_width_with_a_fractional_padding_is_answered_exactly` (cache_precision_tests.rs:373; typed.rs:1275, 1758).
- L2: medians recomputed from the logs, 6,688,149,646 -> 6,750,776,337 (x1.0094); misses 170,007 both schedules;
  substitute baseline accepted by performance-dx-lead as D387 (gate (5) read on D372's own definition, x1.0069).
- L3 FIXED: rerun 2,407 off / 2,207 on, misses 2,401 / 2,001, measures 800 / 800 (typed_layout.rs:2045).
- L4, L5 FIXED (ADR-0027:468; handoff).
- r2 restructure: `has_answer` normalises then picks the mode flag; `has` and `get` share `at_known_height`; no new
  stale-answer path.

## Claude: PASS
- L2, L4, L5 FIXED; note N kept as stated (gate (1)'s class-11 proof is the engine-level question generator).
- Repro rerun after the restructure (deleted after): mixed and wide trees equal the cold rebuild on four schedules,
  fresh and resized; wide trees do the same work on every schedule. cache_precision_tests 7/7.
