# SELECT-OPEN-ALLOC r1 review brief (#1134)

Engine lane, cap 3. This is r1, so you hunt. Two families review independently: Codex and Claude.

## Read first
- `docs/m10/select-open-alloc-handoff.md`: the goal, the site attribution, the reversals and the merge paths.
- `docs/research-2026-12-13-select-open-alloc.md`
- The diff, read-only: `git diff -- crates/gui/src/text/mod.rs crates/gui/src/text/tests/cluster.rs crates/gui/src/paint.rs crates/shadcn/tests/slice_measure.rs`
- AGENTS.md Principles.

## Claim under review
An item-aligned Select opened for the first time in release costs 1,879 frame allocations at 1k options and 1,877 at
10k. Before the change it cost 2,344 and 2,342. The ceilings are 2,029 and 2,027. Bindings stay at 9, setups and
unmounts at 0.

The change has two mechanisms:
1. **Text properties.** The text system reuses its family-name buffer and borrows the property arrays when it calls
   Parley. It no longer allocates three temporary vectors per shaped label.
2. **Paint recording.** A chunk that was empty before now records into painter scratch. A chunk that is still empty
   keeps its immutable display when the attribution site matches. Every other chunk reserves room for its actual
   item count, so it no longer starts from a predicted capacity of zero.

## Hunt for (code path plus a repro you ran, or it is PLAUSIBLE)
- **Value changes.** Does any shaped text or recorded display now differ from a cold build? Look especially for stale
  scratch:
  - a borrowed property array that outlives its style;
  - a family-name buffer that is not cleared between labels;
  - a fallback list mixed up between a paragraph and its styled runs.
- **Kept displays.** Check the reuse rule "a still-empty chunk keeps its immutable display when the attribution site
  matches". Can a chunk that changed attribution or content keep a stale display, or a wrong hit or accessibility
  attribution? Does the D-cold check (`GUI_COLD_CHECK=1`) catch it?
- **Scratch lifetime.** Can scratch retained in Painter or TextSystem grow without bound? Can it cause re-entrancy
  problems, for example a paint or shape call nested inside another? The threat model requires that ordinary wrong
  app code (a panic mid-paint, re-entry) leaves the engine correct.
- **Measurement.** Is the budget test honest? Does it measure the real first-open frame, and would it fail on the two
  reversals in the handoff table? Are measure counts (setups, unmounts, bindings) unchanged?
- **Library rules.** No panic paths and no silent value change in library code.

## Rules
- Read-only. Repro tests go only in your own `crates/<crate>/tests/poc_select_open_alloc_<you>.rs`, deleted after.
- Prefix cargo with `SHADCN_RS_AGENT=SOA-REVIEW-<you>`. Run filtered tests only, plain and with `GUI_COLD_CHECK=1`.
- No git writes, no /tmp. No full suites.
- Classify each finding as IMPORTANT, NIT or PLAUSIBLE. An IMPORTANT finding needs a code path and a repro you ran.
- Verdict: PASS or FAIL.

Codex writes its report to `docs/m10/review-select-open-alloc-r1-codex.md`. Claude returns its report as text.
