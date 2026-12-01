# API round 3 verify (engine lane, final round)

Read:
- `docs/m10/api-r3-brief.md`;
- the "Round 3" section of `docs/m10/api-r1-report.md`;
- decisions D169 (a restyle on a bare control applies to each box it produces) and D170 (Color stays a literal and is clamped where it is used) in `docs/decisions.tsv`.

The changes are uncommitted. LAY-ORACLE round 4's layout edits (`layout/engine`, `layout/referee*`, `patch.rs`, `tests/common/oracle.rs`) are out of scope.

This round only verifies; do not hunt. Check:

1. **Your round 2 finding: FIXED or NOT FIXED.**
   - **Claude:** a Field with a `show` child, at Responsive or bound orientation, renders and doesn't panic. The same goes for button_group and input_group with show and each children.
   - **Codex:** Time, DateEntry, DateRange and SystemDate can't be built or field-assigned downstream, and their constructors enforce their invariants. Rerun your own repro.
2. **D169 is applied as decided.**
   - The `expand_control` fault is removed, and the FieldError exemption is gone.
   - A box gets `f` when it is built and drops it when it leaves.
   - Nested controls work.
   - An `f` that reads a signal makes one binding per box, with no remount.
   - The ratchet holds: styled minus plain is ≤ 6 and flat in N. It fails if D169 is reverted.
   - Cold check agrees.
3. **D170 is applied as decided.**
   - One shared clamp helper is used by `over`, `mix`, `with_alpha`, `to_rgba8`, GPU packing and the text and chunk params.
   - It turns NaN into 0, then clamps to 0..=1.
   - The constructors clamp alpha.
   - In-range colours are unchanged, and verdict holds, including FieldResponsive at its 36.7 baseline.
4. **NITs.** The setter and getter collisions are gone (`Fonts::heading`, `CalendarOptions::first_weekday` and `strings`), and `Popper::arrow` takes a value.
5. **The gates.**
   - `tools/check.sh` passes.
   - `score.py --release` R8 passes.
   - `score.py --measure` shows no gated rise.

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a repro that was run.
- Give FIXED or NOT FIXED for each finding, then PASS or FAIL.
- Codex writes `docs/m10/api-r3-codex.md`. Claude replies in text.
