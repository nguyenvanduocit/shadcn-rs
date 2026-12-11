# L2-COUNTS-C r1, review brief (engine lane: Codex + Claude hunt; later rounds verify only)

**Task:** L2-COUNTS-C, issues 97, 98 and 100.
- Canonical: D095, D105, ADR-0027 and ADR-0039; `docs/m10/l2-counts-c-handoff.md` (brief plus the r1 results).
- The orchestrator decided that 97 closes as not reproducible on its stated shape. The deeper case goes to the
  architect as issue 1027 (D095's revisit clause).
- The orchestrator decided that 100 seals both `plan_jobs` and `run_jobs`.

**Scope** (uncommitted diff of these paths):
- `crates/gui/src/layout/engine/{flex,sizing,mod,stack}.rs`
- `crates/gui/src/layout/boxstyle.rs`
- `crates/gui/tests/typed_layout.rs`
- `docs/adr/0027-…`
- `docs/m10/l2-counts-c-seedscan.txt`

## What changed
**98: a typed child laid out twice under a wrap sized by aspect-ratio.**
- `sizing::with_ratio` ran the flex container at the ratio's height first. When the content needed more, it ran it
  again at the content's height, so a child was laid out twice in a final layout.
- Now a flex run stops before it lays out any child when the ratio's height will not hold: a column stops after its
  lines, a row after its cross sizes. One judgement, `Ratio::stands`, decides both cases.
- Boxes are unchanged.
- Generator: a new seed range, `RATIO_SEEDS`. "One layout per node" is now a failing gate in the bridge region.
- Broken variant: the testing-only `set_whole_ratio_runs`.
- Known gap: a block box with a ratio still runs twice.

**100: `NodeStyle::run_jobs` and `plan_jobs` sealed.**
- Both take a private `Token` as the last argument, as std seals `Error::type_id`.
- `BoxStyle` keeps its overrides.
- Proof: compile_fail E0050 doctests next to a twin that compiles.
- `docs/api/gui.txt` does not change, because `NodeStyle` is public only under the `testing` feature.

**97: closed.**
- Its shape gets one finite width at HEAD.
- The regression test `a_typed_root_under_an_auto_fr_grid_and_a_row_wrap_keeps_to_three_finite_widths` holds the
  bound.

**Gates the engineer reports:**
- `the_bridge_region_scales_by_a_constant_factor` is the same on all 40 lines.
- The generator matches a cold rebuild.
- typed_layout 81/81 and gui lib `layout::engine` 40/40, plain and cold.

## Hunt for
1. **Early stop leaves something unlaid.** Can the early stop in a flex run leave a child unlaid, stale, or laid out
   at the wrong size? Cases to try:
   - `Ratio::stands` says yes, but the second run is skipped;
   - min/max height clamps;
   - a ratio together with a definite height;
   - nested ratio wraps;
   - a row with a baseline;
   - wrap-reverse;
   - an absolute child;
   - a cache entry written by a stopped run and read later (class 11, 13: does the stopped run store a size answer
     the parent then reuses?).
2. **The two `Ratio::stands` call sites can disagree.** Find any case where `with_ratio` keeps the first run while
   the flex run stopped, or the reverse.
3. **The new gate and broken variant are real.** Does the one-layout gate really fail on a double layout? Does
   `set_whole_ratio_runs` leave production unchanged (test-only, no runtime cost)?
4. **The seal is complete.** Can any path outside gui still reach `run_jobs` or `plan_jobs`: a blanket impl, a
   default method that forwards, or `Token` constructible through a public re-export? Does the testing feature leak
   `Token`?
5. **Issue 97's closure holds.** Is the evidence enough, and does 1027's Given/When/Then name a checkable case?

## Rules
- Read-only. Repro tests only in `crates/gui/tests/poc_l2c_<you>.rs` (Claude: `repro_l2c_claude.rs`); delete them
  after.
- No git writes, no /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=L2-COUNTS-C`. Filtered tests only, no whole-crate runs.
- An IMPORTANT finding needs a code path and a repro that was run; without a run repro it is PLAUSIBLE.
- Verdict: PASS or FAIL, with findings.
