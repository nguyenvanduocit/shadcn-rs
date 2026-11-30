LAY-DIRTY round 2 is verification only (engine lane): rerun the round-1 repros and confirm each fix. Do not hunt for new findings.

Rules are the same as `docs/m10/lay-dirty-r1-review-brief.md`:
- Read-only, except ONE check file `crates/gui/tests/qa_laydirty_<tag>.rs` (Claude may use `repro_`), deleted after the runs.
- Run each check plain and with `GUI_COLD_CHECK=1`.
- GUI-TEXT-INPUT also has small hunks in `layout/mod.rs` (an `Extra` field, its initializer, `held_values`) and `layout/patch.rs` (the `Element::Input` arm). They are not LAY-DIRTY's, so ignore them.

The items are in `docs/m10/lay-dirty-r2-brief.md`:
1. **A positioned grid item stays in its old column.** Rerun Codex's check from `lay-dirty-r1-codex.md`, moving grid line 1 to 2: x must be 50, equal to cold. Confirm by reading that every style field deciding the out-of-flow containing area is in the snapshot, and that the generator steps grid placement.
2. **An offstage sibling makes discovery O(N).** Rerun Codex's check: scans must be equal at 100 / 1k / 10k. The engineer reports 6 scans, 3 calls, 2 misses and 0 walks.
3. **The mounted patch-index generator** (required). Confirm that it exists, that it is judged against a fresh `LayoutTree`, and that a broken variant (a dropped slot) is caught.

The engineer's notes are in the "Round 2" section of `docs/m10/lay-dirty-r1-report.md`.

Allowed runs, plain and cold:
- `cargo test --locked -p gui --test lay_dirty --test typed_layout`
- `cargo test --locked -p gui --lib layout`
- release `overflow_measure` with `--ignored`
- your check file

Each item gets FIXED or NOT FIXED, with the run output. Write `docs/m10/lay-dirty-r2-<tag>.md` (Claude: return the text). The verdict is PASS only if items 1 to 3 are all FIXED.
