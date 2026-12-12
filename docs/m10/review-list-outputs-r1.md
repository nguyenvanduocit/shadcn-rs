# LIST-OUTPUTS r1 review brief (engine lane, cap 3; round 1 hunts)

**Canonical design.** These documents define the target. Review against them.
- [ADR-0054](../adr/0054-a-list-publishes-what-it-laid-out-and-calls-no-owner.md) §2.1, §2.2 and §7 item 2.
- The decisions D411 and D412.
- The research note [steady-list-root](../research-2026-12-12-steady-list-root.md).

**Out of scope.** These belong to later tasks. Do not report their absence.
- The anchor rule (D413). It landed in 83c31cc1.
- The dirty worklist (D414). That is HANDLE-WORKLIST.
- Hook removal and caller ports. Those are ON-LAYOUT-REMOVE and LIST-OUTPUTS-PORT.

**Engineer report.** See [list-outputs-handoff](list-outputs-handoff.md): its changes, its red-before evidence, the
contract tests and its merge paths.

## What to check

1. **Outputs.**
   - `view`, `rows`, `stick`, `wheels` and `focused_row` are written only when their value changes.
   - Owners that `derive` or `watch` see them in the same frame.
   - Feedback loops end, and the pass limit names the effect.
2. **`Stick`.**
   - Free, End and Row{edge, margin, hold, then_end} behave as the ADR says.
   - A user scroll releases the stick. Reaching the end re-arms it.
   - End space is computed by the engine.
   - A growing reply is held until it outgrows the room.
3. **Failure classes** ([docs/failure-classes.md](../failure-classes.md)).
   - Check 1 (panic), 2 (re-entry), 3 (dispose mid-flight), 9, 11, 13, 37 and the new 57.
   - Ordinary wrong owner code must leave the engine correct.
4. **Referee independence (class 35).** This was the lesson of the last three tasks; see
   [loop breaking](../process-loop-breaking.md).
   - Do the seeded referees judge outputs and stick from the frame tree and the test's own row model?
   - Or do they read engine fields and rules?
   - Inject a fabricated value into the live path, and show whether the referee catches it.
5. **Steady cost.**
   - A resting list must do no new work per frame.
   - Check `score.py --measure` counts and the STEADY-INSTR harness. Do not run a bench.
6. **Public API.**
   - `ScrollHandle::follow_end(bool)` and the `ListState` additions must match ADR-0054 §2.1 and §2.2, and add nothing
     more.
   - Check that the API snapshot in docs/api/gui.txt is updated.

## Rules

- You are read-only.
- Repros go only in `crates/gui/tests/poc_<tag>.rs` (Claude: `repro_<tag>.rs`). Delete them when you are done.
- Use `SHADCN_RS_AGENT=LIST-OUTPUTS-REV` for Codex and `LIST-OUTPUTS-REV-C` for Claude.
- Run filtered tests only (D238). Make no git writes.
- An IMPORTANT finding needs a code path and a repro that was run.
- End with a verdict: PASS or FAIL.
