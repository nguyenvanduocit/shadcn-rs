# Review brief: PAINT-CLIP-BOUND r1 (engine lane, cap 3, round 1 = hunt)

**Canonical sources.**
- Brief: `docs/m10/handoff-paint-clip-bound.md`, including the Round 1 report at its end.
- Issue: 758.
- Research note: `docs/m10/research-2026-12-09-paint-clip-bound.md`.
- Invariant: every step equals a cold rebuild, and a read invalidates one phase of one node (AGENTS.md).

**Scope.** The uncommitted diff in `crates/gui/src/paint.rs` (about line 2766) and
`crates/gui/src/list/virtual_list/windowed/tests.rs`. Ignore chatcn and other agents' files.

**Checks.**
1. Root cause. The fix lets placing a clip owner refresh its clip bounds through the normal property-write
   path. Is that the transition that broke? Does it also cover the other cases where an ancestor's size
   changes and a retained descendant's clip is not repainted?
   - nested scroll containers;
   - a bound width;
   - a clip owner whose children are all retained;
   - non-list clips such as `overflow: hidden` divs;
   - a layer or popover holding a clip.
2. Cost. Is there any new per-row or per-frame work? A steady frame must stay redraw-free, and a write must
   happen only when the bounds actually change. Do the `score.py --measure` counts stay flat? Run only the
   relevant harness, if one exists.
3. The test and the generator.
   - The regression fails without the fix.
   - The generator's bound-size edits are judged against an independent cold rebuild.
   - The broken variant would really be caught.
4. Failure classes in `docs/failure-classes.md` that the change touches, in particular 7 (nesting), 9 (state
   introduced later) and 11 (a referee sharing the path it checks).

**Rules.**
- Read-only, except one `repro_<tag>.rs` per finding, deleted afterwards.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-PCB-<you>`.
- Filtered tests only, run plain and with `GUI_COLD_CHECK=1`. Never a full suite or a whole crate.
- An IMPORTANT finding needs a code path and a repro that was run; otherwise mark it PLAUSIBLE or NIT.

**Verdict.** PASS, or FAIL with findings: severity, file:line, the repro command and its result.
