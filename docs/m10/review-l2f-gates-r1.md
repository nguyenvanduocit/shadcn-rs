# L2F-GATES r1, review brief (engine lane: Codex + Claude hunt; later rounds verify only)

**Task:** L2F-GATES, issues 101, 1027, 1031.
- Canonical rules: D397, D399, D402 (supersedes D398's bound) and D403 (amends D397 (d)).
- Engineer's account: the "Round 1 (engineer)" and "Round 1, after D402 and D403" sections of
  `docs/m10/l2f-gates-handoff.md`.
- Run logs: `docs/m10/l2f-gates-r1-*.log`.

**Scope** is the uncommitted diff of:
- `crates/gui/src/layout/engine/{cache,typed,mod}.rs`
- `crates/gui/tests/typed_layout.rs`
- `crates/gui/examples/layout_bench.rs`
- `tools/measures.txt`
- ADR-0027
- the appended rows in `docs/m10/measures.tsv`

## What changed
- **D397 gates in `check_passes`:**
  - (a) no question repeats in a pass;
  - (b) at most 1 W and 1 B per (width, height) cell;
  - (c) a tripwire at `ROOT_FINITE_CEILING = 8` distinct finite widths or heights, at a region root or below.
  D095's fixed counts are gone.
- **D398 structural exemption.** Only a baseline-aligned child of a CSS flex row whose layout reads the row's height
  may be laid out twice. D402 later replaces this with one layout per pass; that work is L2F-BASELINE.
- **D399:**
  - (1) `check_passes` faults fail the generator again.
  - (2) G4: misses and node counters must be equal on all four schedules, at every step.
  - (3) G1(a) ratchet: a `LAYOUT-BENCH-MEASURE` harness in `tools/measures.txt` gives 170,007 misses on both
    schedules.
- **D403.** Depth chains are judged in their tail: at depth 24, misses and measures per node must be at most 1.05×
  depth 12. The wide half stays at x1.5.
- **Known reds kept as named ignored tests:**
  - #1084: 31 seeds listed in `ISSUE_1084_SEEDS`, which the generator and the boundary referee skip. Goes to
    L2F-BASELINE.
  - #1085: a ratio column chain. Goes to L2F-RATIO-DEPTH.

## Hunt for
1. **Is each gate sound and complete?**
   - Can a real repeat slip past (a)? Look at keys that collapse two questions, and probes vs measures.
   - Is the (b) cell right where a width reads no height?
   - Does (c) count both finite widths and finite heights, measured and probed?
   - Does each broken variant really prove its gate? Is any proof only a hand-fed counter, where it should be an
     engine variant?
2. **Is the 1084 skip list exact?**
   - Does it skip only those 31 seeds?
   - Could the skip hide a different failure on those seeds, such as a boxes-vs-cold mismatch? Skipping should only
     waive the layout count, not the cold check. Check this.
   - Is the boundary referee's exclusion justified?
3. **G4.** Is it compared at every step, for every node and every counter, on all four schedules, including
   batched parallel?
4. **The G1(a) ratchet.** Does `score.py --measure` really fail on a rise? Is `layout_misses` an exact key or a
   ratchet key? A drop must not fail.
5. **D403 tail rule.**
   - Are 12 and 24 multiples of every chain's period?
   - Can a chain that truly grows, for example logarithmically, pass x1.05 between 12 and 24?
   - Is the 1085 test red today, and named?
6. **No engine behaviour change.**
   - Do `cache.rs`, `typed.rs` and `mod.rs` change what the engine does, or only what is counted?
   - Does `layout_bench` give the same counts?
7. **ADR-0027.** Does the Counts amendment match D397, D402 and D403?

## Rules
- Read-only.
- Repro tests only in your own file, deleted after:
  - Codex: `crates/gui/tests/poc_l2fg_codex.rs`
  - Claude: `crates/gui/tests/repro_l2fg_claude.rs`
- No git writes, no /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=L2F-GATES`. Filtered tests only.
- An IMPORTANT finding needs a code path and a repro that was run. Without a run repro, it is PLAUSIBLE.
- Another engineer (SCROLL-OVERFLOW-RANGE: `layout/place.rs` and layout engine algorithm files outside this
  scope) may be editing. Ignore their files.
- Verdict: PASS or FAIL, with findings.
