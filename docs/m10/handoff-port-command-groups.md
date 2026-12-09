# Handoff: PORT-COMMAND-GROUPS (port lane, cap 2; issue 757)

**Goal.** Command and Combobox flat rows answer `ListRows::group_heading`, so their windowed groups sit
inside AccessKit group nodes the way Select's do since LIST-GROUP (D278, commit 6a88aa3e).
- Command rows: `crates/primitives/src/command.rs` `Row`, and `crates/shadcn/src/command.rs` around
  line 490.
- Select is the model to copy: `crates/primitives/src/select.rs` `Options::heading_of_row` and
  `crates/shadcn/src/select.rs` `Flat`.

Canonical: D278 in `docs/decisions.tsv`, `docs/m10/design-2026-12-09-list-group.md` and ADR-0021's D278
paragraph.
- Item identity must not depend on group membership or group position.
- Set position counts across the whole listbox.
- Separators are not read.

**Port lane.** No engine change. If you need one, stop and run `guard.py issue`.
- Add scenario tests for the behaviour: an option scrolled away from its heading stays in its group, and
  moving an option between groups keeps its mount. Run them plain and with `GUI_COLD_CHECK=1`.
- The scoreboard must not get worse.
- One Codex review for IMPORTANT findings, cap 2.

Claims: `crates/primitives/src/command.rs`, `primitives/src/combobox.rs`, `crates/shadcn/src/command.rs`,
`shadcn/src/combobox.rs`, `shadcn/tests/slice.rs` and this handoff. You may also edit API snapshots and
test files your change forces; list them.

## Round 1 report

- Command and Combobox now declare named windowed groups through `ListRows::group_heading`.
  AccessKit keeps the heading when it scrolls out of view, numbers options across the listbox,
  and skips separators. Item keys use the value and its occurrence across the list. Moving a
  built option between groups keeps its body mounted.
- Seven focused tests passed plain and with `GUI_COLD_CHECK=1`. They cover offscreen headings
  in both widgets, a Combobox group move, duplicate-value keys during filtering, and the four
  Command scenarios in the primitive list fixture.
- Tests changed in `crates/primitives/src/command.rs`, `crates/primitives/tests/select_lists.rs`,
  and `crates/shadcn/tests/slice.rs`. Updated
  `crates/primitives/tests/snapshots/select_lists__command_a11y.snap` and `docs/api/primitives.txt`.
- Scoped `tools/check.sh` passed, including the scoreboard ratchets. Issue 757 is fixed.
  No follow-up issues were filed. Changes are uncommitted.

## Round 2 report

- The pre-port item key used the source section index, item index, and value. The
  review move already changed that key. The Command and Combobox data API supplies
  no author key, so the existing remount behavior for this unkeyed duplicate move
  is preserved. Filed author-supplied keys with the architect as issue 759.
- Added the enabled `Same` crossing a disabled `Same` repro in
  `crates/shadcn/tests/slice.rs`. It confirms two mounts and one unmount. The
  distinct-value move still confirms one mount and zero unmounts. Both tests
  passed plain and with `GUI_COLD_CHECK=1`.
- Scoped `tools/check.sh` passed. Issue 757 remains fixed. Changes are uncommitted.
