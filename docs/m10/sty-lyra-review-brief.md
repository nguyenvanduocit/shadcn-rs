# STY-LYRA r1 review brief (port lane: one Codex review, IMPORTANT findings only, cap 2)

**Scope.** STY-LYRA's uncommitted work. The handoff is `docs/m10/sty-lyra-r1-report.md`; the brief is
`docs/m10/styles-brief.md`; D185 (React reference) and D186 (design fields are residual, roles first) apply.
- `crates/shadcn/src/design/lyra.rs` and Lyra's hunks in `design.rs`, `design/parts.rs`, `design/vega.rs`.
- Lyra's claimed components: accordion, alert, attachment, badge (new `Badge` builder), button, button_group, card,
  carousel, command, label, marker, menubar, navigation_menu, pagination, progress, radio_group, sidebar, tabs,
  toggle. Their callers in `examples/docs/docs/fidelity.rs`, `examples/stress/scenes.rs`.
- The comparator background fix in `crates/shadcn/examples/docs/verdict.rs` (`reference_crop`).
- `baseline/lyra.tsv`, the lyra row in `floor.tsv`, and Lyra's rows in `baseline/vega.tsv`.

Out of scope: combobox and chart API gaps (a follow-up task), STY-NOVA / STY-MAIA hunks, DOCS-REACT's docs pages,
the gui crate.

**Rules**
- Read-only. No shell rewrites, stash, restore, reset, clean, branch, worktree, /tmp or other target dir.
- A PoC goes in a new `crates/shadcn/tests/poc_lyra_<tag>.rs` and is deleted before you report.
- Narrow tests only, plain and with `GUI_COLD_CHECK=1`. Use `VERDICT_PORT=5330` for any verdict run.

**Probe**
1. **Comparator fix is sound.** Background from the uncropped page: does it hold on dark pages, gradient or
   image backgrounds, and specimens touching the page edge? Could it inflate or deflate any class of demo?
2. **Vega unchanged** on badge, accordion, progress, marker against `baseline/vega.tsv`.
3. **Lyra matches React** (`crates/shadcn/verdict/react/.shadcn-ui`, lyra style) on two families at least:
   geometry, fill, border, light and dark, focus/disabled.
4. **Badge builder.** Order independence of setters (padding_x vs marked sides, icon_start/icon_end, explicit icon
   sizes), and the public API is additive and D165-shaped.
5. **Live style switch** keeps state (open accordion, active tab) with 0 setups and 0 unmounts (classes 18, 27).
   Accordion stays at 3 bindings; no new per-row binding (class 13).
6. **D186.** Each new Design field is residual, typed, no `Option`, with a `Ladder:` tag and all eight values.

**Verdict:** PASS, or IMPORTANT findings, each with a code path and a repro you ran. Write it to
`docs/m10/sty-lyra-review-codex.md`.
