FOCUS-CHAIN round 2 is verification only (engine lane): rerun the round-1 repros and confirm each fix. Do not hunt for new findings.

Rules are the same as `docs/m10/focus-chain-r1-review-brief.md`:
- Read-only, except ONE check file `crates/gui/tests/qa_focuschain_<tag>.rs` (Claude may use `repro_`), deleted after the runs.
- Run each check plain and with `GUI_COLD_CHECK=1`.
- Other agents are editing PORT-overlay and PORT-menu files at the same time. A shadcn build failure in their files is not this review's to judge.

The items are in `docs/m10/focus-chain-r2-brief.md`:
1. Sibling scopes closing together restore by declaration order. Rerun Codex's `closing_siblings_restores_the_focused_scopes_trigger` (in `focus-chain-r1-codex.md`).
2. Nested scopes opening in one settle: an outer and an inner scope open together, then only the inner one closes. Focus must go to the outer button, modal and non-modal (`focus-chain-r1-claude.md`, IMPORTANT 1).
3. Chain growth over 1,200 chained dialog swaps: bytes per settle and chain length must stay flat (Claude IMPORTANT 2).
4. Releasing a focus scope keeps region focus. Rerun `removing_scope_preserves_region_focus` (in `layer-policy-r1-codex.md`).
5. A changed `return_to` rebuilds the chain head. Rerun `changed_restore_target_is_used_on_close` (in `layer-policy-r1-codex.md`).
6. The generator covers nested and co-opening scopes and siblings closing together. Confirm by reading that it would fail on items 1 and 2.
7. PLAUSIBLE: a double publish keeps the closing-scope link.

The engineer's notes are in the "Round 2" section of `docs/m10/focus-chain-r1-report.md`. The diff is `git diff -- crates/gui/src/focus.rs crates/gui/src/layout/patch.rs`, plus `crates/gui/tests/focus_chain.rs`. `patch.rs` was committed in 841e0981, so the diff shows only FOCUS-CHAIN's hunk.

Allowed runs:
- `cargo test --locked -p gui --test focus_chain --test layers --test layer_policy`
- `cargo test --locked -p shadcn --test flow_menu dropdown_dialog_toast_returns_focus_to_the_menu_trigger`, if shadcn builds
- your check file

Each item gets FIXED or NOT FIXED, with the run output. Write `docs/m10/focus-chain-r2-<tag>.md` (Claude: return the text). The verdict is PASS only if items 1 to 5 are all FIXED.
