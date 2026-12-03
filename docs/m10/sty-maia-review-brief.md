# STY-MAIA r1 review brief (port lane: one Codex review, IMPORTANT findings only, cap 2)

**Scope.** STY-MAIA's uncommitted work. The handoff is `docs/m10/sty-maia-r1-report.md`; the brief is
`docs/m10/styles-brief.md`; D185 (React reference), D186 (design fields are residual, roles first), D187 (Preset) and
D189 (one typography binding per table container) apply.
- `crates/shadcn/src/design/maia.rs` and Maia's hunks in `design.rs`, `design/parts.rs`, `design/vega.rs`.
- Maia's claimed components: bubble (reaction anchoring), code_block, empty (`description_with`), item (`ItemSize::Xs`,
  `ItemSizeParts`, `description_with`), kbd, message, spinner (explicit 16 px default), table (presets in
  `Groups::new`), toggle_group (spacing default 2), trace.
- `baseline/maia.tsv`, the maia row in `floor.tsv`, `docs/m10/sty-maia-react-below-99.tsv`, Maia's rows in
  `baseline/vega.tsv`.

Out of scope: STY-NOVA / STY-LYRA hunks, DOCS-REACT's docs pages, the gui crate, issues already filed for STY-API
(markdown leading, message-scroller opening position and content inset).

**Rules**
- Read-only. No shell rewrites, stash, restore, reset, clean, branch, worktree, /tmp or other target dir.
- A PoC goes in a new `crates/shadcn/tests/poc_maia_<tag>.rs` and is deleted before you report.
- Narrow tests only, plain and with `GUI_COLD_CHECK=1`. Use `VERDICT_PORT=5350` for any verdict run.

**Probe**
1. **Vega unchanged** on table, item, toggle-group, bubble, spinner against `baseline/vega.tsv`. ToggleGroup
   spacing default 2 is from React `toggle-group.tsx:26`; check that no vega demo silently moved.
2. **Maia matches React** (`crates/shadcn/verdict/react/.shadcn-ui`, maia style) on two families at least:
   geometry, fill, border, light and dark, focus/disabled/pressed where they apply.
3. **Counts.** docs/sort 406, docs/filter 1197, docs/navigate 388 (D189). Table cells and item rows add no per-row
   binding (class 13); a design switch costs k per preset, not per row.
4. **Live style switch** keeps state (selected toggle, scroll, sorted column) with 0 setups and 0 unmounts
   (classes 18, 27). Watch values captured at setup in table presets and item sizes.
5. **D186 and API.** Each new field is residual, typed, no `Option`, `Ladder:` tagged, all eight values listed.
   `description_with` on Empty and Item: does the closure compose with the design role (a later design switch still
   updates the styled description) and is the API D165-shaped?

**Verdict:** PASS, or IMPORTANT findings, each with a code path and a repro you ran. Write it to
`docs/m10/sty-maia-review-codex.md`.
