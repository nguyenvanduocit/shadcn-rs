# Review brief: FRAME-SLOT r1 (engine lane, cap 3)

## Canonical design

- **ADR-0046** (`docs/adr/0046-frame-entries-are-addressed-by-stable-slot.md`, D247).
- **D260** gives the perf conditions. D263 amends them: the window-shift gate moves to LIST-COORDS, and EXACT keys are
  added. D267 amends D263's 17-placement ceiling.
- **D268**: the hit table stays in paint order, rebuilt by one `Frame::walk()` at publication. A `Hit` names its target
  by `NodeKey` plus a generation-checked `Slot`. No order labels, and no `before()` on a hit path.
- **Amendments recorded in the handoff:** `before()` costs O(depth + sibling distance) and is for diagnostics only; the
  all-page B0 run is deferred to RELEASE per D238.
- The brief, research and r1 report are in `docs/m10/handoff-frame-slot.md`, from the "r1 engineering report" section on.
  The research note is `docs/research-2026-12-08-frame-slot.md`.

## Scope

The scope is the uncommitted diff of FRAME-SLOT's claimed paths. `python3 .claude/guard/guard.py status` lists them;
they cover gui layout, frame, paint, compositor, clip, access, focus and the callers.

Ignore these, which belong to other tasks:
- chatcn batch work, except FRAME-SLOT's three reader hunks (`chatcn/src/gallery/mod.rs:333`,
  `tests/it/blocks.rs:114`, `tests/it/microinteractions_b50.rs:401`);
- GUI-MONO-1B in `crates/gui/src/value.rs`.

## Hunt for

1. **Slot safety.**
   - A removed or offstage node's old slot must never resolve to its replacement. Check hit targets, wheel targets,
     focus and accessibility.
   - Is a slot whose generation would wrap retired?
   - What happens on disposal mid-flight and in panic paths (failure classes)?
2. **Links and log.**
   - Do moves, inserts and removals across nested page and layer parents keep parent, child and sibling links consistent?
   - Does the frame log deliver every change to each individually paced reader exactly once, including across a trim
     and multiple passes in one frame?
3. **Cold equality.**
   - Does every step match a cold rebuild?
   - Is the identity referee independent of the live links? Show that a broken variant is caught.
4. **Order.**
   - Do paint order and hit order (the topmost hit) match the declared order after reorder-only changes (typed.rs
     order-only exclusion)?
   - The chunk order by stable ID: can a reused chunk be published out of order?
5. **Performance conditions.**
   - FRAME-MEASURE numbers: insert is 2 placements and 19 publication allocations, flat across N; steady is 0 walks
     and 0 allocations; hit visits are at or below the before numbers.
   - Is `Option<Slot>` 8 bytes, and are `Slot`, the links and the change log crate-private?
   - Tab does at most one walk.
   - The message-scroller peak commit allocations went from 653 to 657. Check whether FRAME-SLOT caused this.
6. **Public API.** `Frame.nodes` is removed and `Frame::walk()` added. Is the sweep purely mechanical, with no behaviour
   change in callers?

## Rules

- Source is read-only. You may write only a PoC test, `crates/gui/tests/poc_fs_<you>.rs`, which you delete afterwards.
- An IMPORTANT finding needs a code path and a repro that you ran. A finding without both is PLAUSIBLE.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-FS-<you>`. Run only filtered tests, plain and with
  `GUI_COLD_CHECK=1`. Never run a full suite, the all-page bench or `score.py --measure` over everything. You may run
  the FRAME-MEASURE harness alone.
- The verdict is PASS or FAIL. List the findings as IMPORTANT, NIT or PLAUSIBLE, each with file:line.
