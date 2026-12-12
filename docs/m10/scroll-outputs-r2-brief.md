# SCROLL-OUTPUTS r2 brief (engine lane, round 2 of 3)

r1 failed on both reviews:
- `docs/m10/review-scroll-outputs-r1-codex.md`: 6 IMPORTANT findings.
- `docs/m10/review-scroll-outputs-r1-claude.md`: 1 IMPORTANT finding, the same as Codex's finding 2.

The architect then ruled the design. These sources are canonical for r2:
- ADR-0054 §2.6, as amended;
- D431 and D432 in `docs/decisions.tsv`;
- the new failure class 60, "A command that subscribes its caller", in `docs/failure-classes.md`.

## A. Getters and commands (D431): Codex 2 and 3, Claude 1, #1101

- Getters read the published snapshot and are tracked.
- Commands are every method that writes or requests, including primitives Select `reveal_row` and `step`. A command
  runs its whole body untracked through one command entry. It reads only the live model:
  - current extents and length, after this turn's splices;
  - the pending request slot.

  A command never calls a public getter.
- A debug fault names any command that adds a dependency to its caller.
- A primitives or shadcn command that needs geometry delegates to a gui command.
- A write in the feedback step forces another pass only if it actually marks work. This is #1101, now on this card.
  Codex's `poc_unread` gives the pass counts.
- Repros to make permanent, red then green, plain and cold:
  - Claude's command-in-effect case. A wheel of 60 must leave the list at 60, and the effect must run once.
  - Codex's `poc_reveal_command`.
  - Codex's `poc_append_then_reveal`. Top must reach 1,920 in the same frame.
- Generator: a broken variant where a command reads through a getter is caught (class 60).

## B. The pass limit (D432): Codex 1, 4, 5, 6

- The last permitted pass publishes nothing. Its outputs wait for the first feedback step of the next frame, which runs
  at once. The frame, its bindings and the cold rebuild therefore all read one snapshot.
- That pass still takes in its measurements and derives its anchor. It never restores old state.
- Keep the applied offset, the pending request and the generation apart from layout geometry. `reset` clears the
  geometry and keeps those three.
- A ScrollHandle has one request slot with a generation. A newer request replaces the older one whole, so an old jump's
  bookkeeping cannot cancel a newer reveal (Codex 1).
- Repros to make permanent:
  - `poc_reveal_after_overshoot`: the result must be 0, not 400.
  - `poc_list_fourth`: the publication must equal the presented boxes.
  - `poc_fourth_binding`: 280, and cold equal.
  - `poc_fourth_reset`: no cold panic, and the position kept.
- The thumb lagging one frame at the limit is accepted (D432).
- Generator: these broken variants must be caught:
  - a last pass that publishes;
  - a `reset` that clears the generation;
  - an older request that clears a newer one.

## C. NIT

Add `#[track_caller]` and `self.used()` to `reveal_child` (`scroll.rs:684`).

## Keep

- 0 owner runs at rest.
- `score.py --measure`: no REGRESS.
- The scoped `tools/check.sh` passes.
- Do not touch the L2F-BASELINE layout engine files.
- #1117 (Select allocations) stays with PERF-DX. Claude's evidence (the `Heights` clone held across edits) has been
  added there.

## Handoff

Add an "r2" section to `docs/m10/scroll-outputs-handoff.md` with the updated merge paths and the contract-tests line.
