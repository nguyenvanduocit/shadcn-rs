# STY-NOVA r1 review brief (port lane: one Codex review, IMPORTANT findings only, cap 2)

**Scope.** STY-NOVA's uncommitted work. The handoff is `docs/m10/sty-nova-r1-report.md`; the brief is
`docs/m10/styles-brief.md`; D185 (React reference) and D186 (design fields are residual, roles first) apply.
- `crates/shadcn/src/design/nova.rs` and Nova's hunks in `design.rs`, `design/parts.rs`, `design/vega.rs`
  (other styles' presets get the same new fields: check all eight values listed in the report).
- `select.rs` (ported to `gui::Preset`, D187), `input_group.rs` (AddonKey, `InputGroupControl::read_only`),
  `field.rs` (disabled-group dim), `avatar.rs` (sizes, badge, group count), `questionnaire.rs`, `number_field.rs`,
  `calendar.rs` / `range_calendar.rs`, `label.rs` (`Leading::Snug`).
- `crates/shadcn/verdict/baseline/nova.tsv`, the nova row in `floor.tsv`, `docs/m10/sty-nova-react-below-99.tsv`.

Out of scope: STY-MAIA and STY-LYRA hunks (bubble, code_block, table, toggle_group, badge, accordion, chart, ...),
DOCS-REACT's docs pages, and the gui crate (GUI-PRESET, reviewed separately).

**Rules**
- Read-only. No shell rewrites, stash, restore, reset, clean, branch, worktree, /tmp or other target dir.
- A PoC goes in a new `crates/shadcn/tests/poc_nova_<tag>.rs` and is deleted before you report.
- Narrow tests only, plain and with `GUI_COLD_CHECK=1`. Use `VERDICT_PORT=5320` for any verdict run.

**Probe**
1. **Vega unchanged** on the touched families: sample select, input-group, field, avatar against `baseline/vega.tsv`.
2. **Nova matches React** (`crates/shadcn/verdict/react/.shadcn-ui`, nova style): geometry, fill, border,
   light and dark, focus / invalid / disabled where they apply. Check two families at least.
3. **Live style switch** keeps state (open select, focus, typed value) with 0 setups and 0 unmounts; look for
   values captured at setup (classes 18, 27).
4. **Counts.** select options must stay at 4002 / 40002 bindings (Preset: 0 per row). No new per-row binding (class 13).
5. **D186.** Each new Design field is residual (no role or derivation covers it), typed, no `Option`, with a
   `Ladder:` tag and all eight sheet values. The public API additions are additive and D165-shaped.
6. **read_only**: a bound source toggling while focused; typing, paste and IME commit are blocked; selection works.

**Verdict:** PASS, or IMPORTANT findings, each with a code path and a repro you ran. Write it to
`docs/m10/sty-nova-review-codex.md`.
