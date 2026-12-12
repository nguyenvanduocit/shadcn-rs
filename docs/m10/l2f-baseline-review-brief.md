# L2F-BASELINE r1 review brief (engine lane, cap 3; r1 hunts, later rounds verify only)

Canonical: ADR-0055 §2 (baselines in every answer; D402, D418) and D430 (B key projected on what the whole answer reads,
`baseline_reads_height`; D372 known-height path only when both flags are false; D397(b) cell = projected key; the cold
`Precision::Off` referee judged by its own question identity). ADR-0027 Counts. Issues 1084, 1087, 1088.
Engineer's evidence: `docs/m10/l2f-baseline-handoff.md` (merge paths and contract-tests line at the end).

Rules: read-only. No edits outside your own `crates/gui/tests/poc_<tag>.rs` repro files (delete them after). No git writes,
no /tmp, no full suites: run only filtered tests and your repros, with `SHADCN_RS_AGENT=L2F-BASELINE-REVIEW-<you>`.
An IMPORTANT finding needs a code path plus a repro you ran (plain and `GUI_COLD_CHECK=1` where it applies); without a run
repro it is PLAUSIBLE. Sub-visible numeric differences are NIT. Out-of-scope findings: list them as "file as issue".

Hunt for:
1. Correctness vs a cold rebuild and vs Chrome: baselines of nested baseline rows, grid baseline shims, ratio boxes
   (tentative then settled height), stretch, out-of-flow children, RTL, wrap.
2. D430 soundness: every place `baseline_reads_height` is false must really not read height (typed start-aligned
   containers; a child on the baseline path sized from height). A false flag is a stale cached baseline.
3. One layout per node per pass by induction: any remaining path that lays out outside its parent's single layout
   (deferred jobs on dirty paths, viewport pass owning root placement).
4. Referee independence (class 35): do the new referees and generator variants compute from the test's own model, or do
   they read the engine's key/counters? Does each broken variant really fail?
5. Release-path cost: layout_bench 5000 cold must stay at 170,007 misses, 60,000 leaf measures; no new allocation steady.

Verdict: PASS or FAIL, findings classified IMPORTANT / NIT / file-as-issue, each with file:line and repro command.
