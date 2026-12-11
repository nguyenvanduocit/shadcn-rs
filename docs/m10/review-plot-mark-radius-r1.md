You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library), uncommitted
working tree. Read AGENTS.md first.

READ-ONLY, except one repro file `crates/gui/tests/poc_pmr_<you>.rs` or `crates/shadcn/tests/poc_pmr_<you>.rs` (Claude
may use `repro_`), deleted when done (it must not stay in the tree). No other edits, no git writes, no /tmp, filtered
tests only (never a whole crate). Prefix every cargo command with `SHADCN_RS_AGENT=PLOT-MARK-RADIUS`. Another engineer
(FIELD-DELTA-MEASURE) edits crates/gui/src/profile, crates/gui-telemetry, tools/field*.py meanwhile.

EVIDENCE: an IMPORTANT finding needs file:line, a repro test in full, and its run output; otherwise PLAUSIBLE.

## Scope
Task PLOT-MARK-RADIUS (engine lane, GPU data chunks; issue 362; ADR-0018; decision D390 in docs/decisions.tsv fixes
the API shape: `Mark::radius<M>(IntoValue<f32>)` = every bar corner / dot radius, tracked; `Mark::corners<M>(IntoValue<Corners>)`
bars only; last setter wins; corners named on a bar standing on its base, mirrored below it (Recharts); shadcn
`ChartMark::Bar { group_padding, bar_padding, radius: Corners }`). Brief + results: docs/m10/plot-mark-radius-handoff.md;
research: docs/research-2026-12-11-plot-mark-radius.md. Files: crates/gui/src/chunk/{plot.rs, tests.rs, kinds/mod.rs,
kinds/bars.wgsl, golden/bars_corners.*}, crates/gui/tests/plot_marks.rs, crates/shadcn/src/chart.rs, shadcn tests
content_measure.rs / draw_batch_measure.rs, docs pages chart.rs and showcase/dashboard.rs, docs/api/{gui,shadcn}.txt
(gui.txt: only the three Mark lines are this task's; the ui_work_ns line is FIELD-DELTA-MEASURE's).

## Look for
- Pixels: shader vs hit test agreement (class 26) at corners, the clamp to half the short side per corner, bars below
  the base (mirror), zero-height and 1 px bars, NaN/inf/negative radii, stacked bars rounding only outer ends, HiDPI
  scale, anti-aliasing at the rounded edge vs Chrome's `<rect rx>`.
- Tracked radius: a change repaints only (0 setups/unmounts, no per-bar work, no layout); a reader that panics leaves
  no partial marks; a steady frame records nothing (class 13).
- The 48-byte uniform layout (`radii: vec4` replacing radius + pads): Rust/WGSL struct agreement (the existing
  `shaders_agree_with_rust` style check, if one covers chunk kinds), alignment.
- Callers: every `ChartMark::Bar` literal and every former `Mark::radius(f32)` caller still means what it meant
  (far-corner callers that now round all corners: is any visual a regression?).
- Library code cannot panic, no unsafe, generic-edge rule (generic setters forward to non-generic helpers).

## Verdict
PASS or FAIL, then `[IMPORTANT|NIT|PLAUSIBLE] file:line — what — repro (run) — fix`. Full report in your final message.
