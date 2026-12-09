# Review brief: GUI-DEFERRED-ROOT r1 (engine lane, cap 3, round 1 = hunt)

**Canonical sources.**
- Brief: `docs/m10/handoff-gui-deferred-root.md`, including its peer note and the Round 1 report.
- Issue: 693. A `deferred` or `deferred_at` element mounted as the Scenario or window root produced no nodes.

**Scope.** The uncommitted diff in `crates/gui/src/element.rs`, `layout/mod.rs`, `layout/write.rs`,
`layout/referee.rs`, `layout/referee/tests.rs` and `crates/gui/tests/layers.rs`. Ignore chatcn and
other agents' files.

**The fix.** A retained viewport anchor routes a root-level deferred declaration through the existing
layer pass, in app windows and in Scenarios alike.

**Checks.**
1. **Root cause.** Is this the right transition? Does it hold in the cases below?
   - An app window (not only Scenario).
   - A resize of the window.
   - A root that switches between deferred and ordinary.
   - Several deferred roots, or a deferred root holding deferred children.
   - Focus and layer order; for example, does a modal layer at the root take focus scopes correctly?
   - The accessibility tree.
   - Disposal.
2. **Identity.** Can the anchor's id collide with or be reused by page nodes? Is the anchor retired when
   nothing uses it? On a steady frame, is there no allocation and no redraw?
3. **Cost.** Does the change add any work to every frame for ordinary (non-deferred) roots? Run
   `score.py --measure` counts only for a harness you consider relevant.
4. **Tests.**
   - The generator's deferred-root edits are judged against an independent cold rebuild.
   - The reported broken variant (anchor retirement disabled) would really be caught.
   - Failure classes in `docs/failure-classes.md` that the change touches: 3 (disposal), 7 (nesting),
     8 (identity) and 9 (introduced later).

**Rules.**
- Read-only, except one `repro_<tag>.rs` per finding, deleted afterwards.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-GDR-<you>`.
- Filtered tests only, run plain and with `GUI_COLD_CHECK=1`. Never a full suite or a whole crate.
- An IMPORTANT finding needs a code path and a repro that was run. Without both, mark it PLAUSIBLE or NIT.

**Verdict.** PASS, or FAIL with findings: severity, file:line, the repro command and its result.
