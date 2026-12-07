You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style. A second reviewer from another model family is reviewing the same change.

Rules:
- STRICTLY READ-ONLY. Do not edit files or change git state, and never run `git stash`.
- Never run `cargo clean`.
- The main tree may not compile right now, because another agent (K2) is mid-edit in layout/binding.rs and value.rs. Review by reading. Run tests only if the tree builds.

## The change: task L0 (plan M12 row L0)
The goal is to count child measures per layout pass by kind, and to have a text leaf return min-content within the same measure pass. Rects must stay bit-identical.

Files changed:
- crates/gui/src/layout/engine/mod.rs: `Stats::asked`/`ran`, `Asks`, `Measure::measure_pair` (its default is two calls), `View::prime_pair`.
- crates/gui/src/layout/leaf.rs: the text leaf overrides `measure_pair`.
- crates/gui/src/layout/engine/row.rs: `probe()` is split out; `flex_base_size` calls `prime_pair` only when it will also ask for min-content.
- crates/gui/src/layout/mod.rs: re-exports `Asks`.
- crates/gui/src/layout/tests.rs: an `asks` module.
- docs/l0-measure-counts-2026-11-24.md.

The implementer reports these results:
- Leaf measures fall by a third on text rows.
- bench: 0 SLOWER.
- verdict: no floor violation.
- Box hashes are identical with priming disabled and enabled.

## Check at least
1. **Bit-identical results.** Does `measure_pair` produce exactly what two `measure` calls would, in every case? Look at the shared paragraph, the free width, font fallback and wrapping modes. Can a cached primed answer go stale: text changed, width changed, scale changed, cold build vs live?
2. **Cache semantics.** `prime_pair` skips leaves that already have answers. Is the key complete? Could the primed min-content answer be served for a different constraint?
3. **Counters.** Are they debug/test-only, or do they cost something in release? Are they thread-safe under the parallel layout islands (pool threads)?
4. **Tests.** Do they prove the claims? Is the bit-hash test meaningful, given that it was captured with priming disabled in the same build?
5. **The doc.** Do the counts match the code?

Tag every finding with a class: systemic, architectural, long-term or minor.

Final: give PASS or FAIL, then the findings ranked important or nit, each with file:line. Be concise.

