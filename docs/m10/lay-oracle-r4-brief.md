# LAY-ORACLE round 4: fix brief (granted by the EM; cap 4, final)

The round 3 verify split.
- **Claude: PASS.** Live matches cold, and it ran 264 single-field edits.
- **Codex: FAIL** (`docs/m10/lay-oracle-r3-codex.md`).

## Status
- Issues 246 and 244, step 0 and the 117 counters: verified.
- Issue 248: not fixed. Live and cold agree, but both are wrong.

## The finding

Seed 212: changing **only** an absolutely positioned child's width (60px → 50%) shrinks its in-flow sibling from 60 px to 43 px.

- **Raw Taffy** keeps the sibling unchanged. Its flexbox filters out-of-flow children when it collects flex items (`references/taffy/src/compute/flexbox.rs:855`).
- **Chromium 156** keeps the sibling unchanged too.
- **CSS Flexbox §4.1** says the same: absolutely positioned children do not take part in flex layout.

The dependency enters in two places, and both include the abspos child:
- `engine/row.rs:447`: the `items_read_width` scan visits every direct child, absolute ones included. A percentage on the absolute child switches `settled_width` to a second pass, and that changes how the real items shrink.
- `tests/common/oracle.rs:93`: the oracle's "intrinsic-row override" makes the same inclusion. Your round 3 regression test asserts the wrong shrink.

ADR-0027's `percent_indefinite` exception is for an in-flow paragraph, not an abspos child.

## Do
1. **Red first.** Flip the seed 212 regression test: in-flow geometry must be unchanged when only the absolute child changes. The child's own size and placement must still be resolved, against the containing block. It must fail on the current tree.
2. **Root fix.**
   - Exclude out-of-flow children from the row's sizing scan (`items_read_width`) and from any other in-flow intrinsic or sizing decision that iterates direct children. Sweep the row, column, stack, block and grid paths, and list each one in the report.
   - Then reconsider the round 3 placement snapshot (`reads_row_width`). If abspos children no longer feed the parent's sizing, the snapshot and the extra parent invalidation may be unnecessary. Remove them if so, and keep the rule simple.
   - The absolute child's own percentage resolution against its containing block stays correct.
3. **The oracle.** Make the `oracle.rs` override skip out-of-flow children as raw Taffy does, so the referee is independent and matches the spec. Show that the oracle now agrees with raw Taffy on seed 212.
4. **Generator step.** Add a check that edits only to absolute children (size, inset, margin, padding, border, overflow, flex props) leave every in-flow node's geometry unchanged. Compare against the pre-edit cold layout, not only live against cold. Run 1,000 seeds or more, plain and cold. Show that the round 3 rule, put back as a broken variant, fails the check.
5. **No collateral damage.**
   - The 117 layout counters stay identical. If one changes because a pass is no longer needed, explain it.
   - The 5 oracle files and `cargo test -p gui --lib layout` pass, plain and cold.
   - The fixes for 244 and 246 still hold.
   - `tools/check.sh` passes.

Add a "Round 4" section to `docs/m10/lay-oracle-r1-report.md`. Don't commit. If this round fails, the finding goes to the architect, not to another round.
