# SLEEP-EPOCH r2 — verify only (D334 R3+R4; review skill §2b)

The r1 brief (`docs/m10/review-sleep-epoch-r1.md`) and its scope still apply. The r1 findings, the merge and the fix
decisions are in `docs/m10/review-sleep-epoch-r1-findings.md`. In r1, Claude gave PASS and Codex gave FAIL with 2
IMPORTANT findings.

The fix decisions:
- **D1.** The date is fixed where it is known. On a jump of more than 1 s, `gui::clock::begin_frame` sets the wall
  anchor (`from` = previous frame's mono + 1 ns).
  - The anchor travels once per change as public `NameDelta::Wall { from_ns, epoch_ms }` in
    `crates/gui/src/profile/pool.rs`.
  - Telemetry dates records from that anchor, not from a worker-side sample.
- **D2.** A RUM event's date is computed once, at creation, and never recomputed.
- **D3.** The investigator orders by `context.mono_ns`.

Also changed: `RULES_VERSION` is now 2, and the fixtures and selftest are updated.

Verify only; this round does not hunt:
1. Rerun the Codex repros from the findings file against the current tree, adapted to the new API where the internals
   moved. Answer FIXED or NOT FIXED for each, with output:
   - finding 1a: a queued pre-sleep frame;
   - finding 1b: a view re-dated after 64 anchors;
   - finding 2: investigator order after a backward wall step.
   Put the Rust repro in `crates/gui-telemetry/tests/poc_sleep_epoch_r2.rs` and run the Python one from stdin. Delete
   the Rust file when done.
2. Report a regression only if you hit it while verifying, for example a steady frame that now sends an anchor. The
   engineer measured FIELD-OBS-MEASURE steady idle: alloc 0, idle_wakeups 0, timed_ops 0.

Rules:
- Read only, except the PoC file.
- Filter every cargo run, and prefix it with `SHADCN_RS_AGENT=REVIEW-SLEEP-EPOCH`.
- No full suites. No git writes.

Verdict: PASS when both IMPORTANT findings are FIXED and no new IMPORTANT finding has a run repro. Keep the report to
20 lines or fewer.
