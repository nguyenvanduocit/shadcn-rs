You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), branch m10-style. The change under review is commit HEAD touching text (`git log -1 --stat`, `git show HEAD`).

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Disk is tight; build only what you need. Other agents are editing now: crates/gui/src/list/*, layout/*, app.rs, testing.rs, holder.rs, clock.rs. If the build breaks briefly, wait and retry.

SCOPE. M15 text bug (plan docs/plan-2026-11-21.md, M15 "Text"; docs/research-2026-11-23-frontiers.md §8.2 around lines 840–1020): `text-wrap: pretty` did nothing on a paragraph of more than 4 lines; ADR-0005 says pretty treats the last four lines as Chromium does. Rank IMPORTANT only real bugs (wrong breaks, alignment or caret/selection/hit-test geometry regressions, cache invalidation errors), real performance/allocation problems, or Chrome divergences the ADR does not record, inside that scope. Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag systemic / architectural / long-term / minor; root cause in one line for systemic/architectural.

Review round 1. Files: crates/gui/src/text/mod.rs, crates/gui/src/text/tests.rs, docs/adr/0005-gui-sets-text-as-blink-does.md.

Claims:
1. pretty breaks the paragraph normally first; if the last line is one word alone and shorter than a third of the box (Blink ShouldOptimize, kShortLineDenominator = 3), it narrows only the last four lines (all lines of a shorter paragraph) by the existing binary search; earlier lines unchanged.
2. The cached result is Fit { from, at } (lines from `from` break at `at`, earlier at the box width); pretty, balance and normal wrap break through one break_fit, line by line, stopping at a clamp's last shown line; uses Parley's set_prior_line_width (public, doc-hidden).
3. A narrowed line is aligned in the whole box (Blink), so wrapped text no longer uses the old global `shift`; non-wrapping text still does.
4. Tests pretty_rebreaks_the_last_four_lines_of_a_long_paragraph (fails with old early return; fails without set_prior_line_width), pretty_leaves_a_last_word_wider_than_a_third_of_the_box (fails without the 1/3 rule); balance test still passes.
5. bench 0 SLOWER; verdict questionnaire/typography/message-scroller/empty/tooltip at baseline.
Admitted: each search step re-breaks the whole paragraph (≈14 steps, only on short orphan, cached per piece+width); width-narrowing approximates Blink's scoring; "one word" = < 2 whitespace words; legacy line-clamp not distinguished; narrowed overflowing lines aligned in whole box.

Look for:
- Caret, selection, hit-testing and IME geometry on narrowed lines (do they use the same per-line offsets as paint?); editing a pretty paragraph (cache keyed right? width change invalidation?).
- RTL and justify/center/end alignment with the removed global shift.
- set_prior_line_width: semantics (is it really per-line from that point? stable across Parley versions — is Parley pinned?).
- Cost: allocation on steady frames, worst case on resize of a long paragraph.
- Whether each test would still pass with its fix removed.

You may run: cargo test -p gui --lib -- text::; GUI_COLD_CHECK=1 for the same.

Final answer: verdict PASS or FAIL, findings ranked important / nit / out-of-scope with class, file:line and a concrete failure scenario. Be concise.

