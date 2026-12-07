# Handoff: GUI-A11Y-SET (engine lane, round 1, cap 3)

Previous engineer (Claude subagent) stopped (session restart + weekly usage limit) while running caller tests. Continue from the working tree; do not discard its edits.

## Task
Design (decided): docs/m10/design-2026-12-07-gui-gaps.md, GUI-A11Y-SET section; decisions D242-D247 in docs/decisions.tsv. Research note: docs/research-2026-12-07-a11y-set.md. Issues: `python3 .claude/guard/guard.py issues GUI-A11Y-SET` (273, 299, 385, 411, 451, 478, 484, 501, 523, 589, 607).
Setters on every node kind, value or closure, bound in the a11y phase like `aria_current`: `aria_busy`, `aria_sort` (None removes in place), `aria_keyshortcuts`, `lang` (effective tag carried down the access walk, sent on every node and text run beneath; AccessKit adapters do not inherit). A change re-sends only the changed node (lang: its subtree). shadcn Button forwards aria-controls and the new setters. Each issue closes when its chatcn/shadcn caller uses the setter.

## State (2026-12-07 ~15:40)
- Implementation is in: crates/gui/src/element.rs, access.rs, access/bound.rs, access/set.rs (new, with the unit tests), crates/shadcn/src/button.rs, shadcn docs pages table.rs / showcase data.rs, and the chatcn callers listed in the task's claimed paths (`python3 .claude/guard/guard.py status` shows them).
- Issue 627 (clippy erasing_op in access.rs) — check it is gone.
- tools/check.sh found 5 clippy -D warnings errors in crates/gui/src/access/set.rs: line ~86 type_complexity, ~380 and ~383 let_underscore_must_use, ~470 arithmetic_side_effects, ~535 redundant_clone. Fix them (no allow attributes unless the workspace pattern allows them with a reason).
- Public API snapshots differ (docs/api/gui.txt, docs/api/shadcn.txt) because of the new setters: regenerate with `python3 tools/public_api.py --write` and check only these additions changed.
- Caller tests: only `send_button_` was confirmed (5 passed, plain). Still to run, each plain and with GUI_COLD_CHECK=1: send_button_, preview_toolbar_is_one_tab_stop, schema_display_, error_groups_, eval_results, translate_toggle, compare_responses, structured_answer, quick_replies, stat_card, timeline_widget, comparison_table, confirmation_card, form_widget, gen_ui, chart, prompt_playground, prompt_template, response_compare, markdown, code_block, ansi_output (adjust names to the tests that exist in crates/chatcn/tests/it/). Tip from the previous engineer: build once with `cargo test -p chatcn --features gallery --test it --no-run`, then run the built binary per filter; group plain runs then cold runs (switching the env does not rebuild, but other agents' chatcn edits can). Also the gui unit tests in access/set.rs and access:: filters, plain and cold.

## To do
1. Clippy-clean your gui files; regenerate API snapshots.
2. Run the gui access tests and the chatcn caller tests above (plain + cold). Fix failures in your paths.
3. MEASURE: nodes that do not use the setters must not gain bindings (a counted test or MEASURE harness; report numbers).
4. `tools/check.sh <your claimed paths>` — failures only in other tasks' files are acceptable; list them.
5. Resolve each issue whose caller now uses the setter (`guard.py resolve <row> fixed "<evidence>"`); leave and list any issue whose caller sits in a path another task holds.
6. Do NOT commit (two-family review next).

## Rules
AGENTS.md Principles; edit only with your file-edit tool; no stash/restore/reset/clean/branch/worktree; no /tmp; no hand-set target dir. Prefix every cargo/check command with `SHADCN_RS_AGENT=GUI-A11Y-SET`. Other agents: ENGINE-COMMIT (gpu/, compositor/, paint.rs, layout/write.rs, patch.rs, layout/mod.rs, motion.rs, chunk/, tests/engine_cost.rs, layers_alloc.rs — under review, do not touch), VERDICT-PARITY (shadcn chart.rs, verdict files), chatcn batches B21-B23 (app_builder, writing, safety, computer_use/mod.rs, generative_ui/mod.rs). Never a full suite.

## Report
Files changed, class -> test table (from the research note / your tests), per issue resolved or left, command results with output, measures.

## Round 2

- Deferred roots now read language through `Frame::up`, and the access walk indexes its declarer links for delta propagation. The platform tree keeps the layer roots under the window. Red in both modes: popup and child tags were `None` at mount and after changing the declarer from `fr` to `de`.
- The AccessKit node builder exposes otherwise-generic containers carrying busy or key shortcuts as groups. Red in both modes: the pinned consumer's `common_filter` returned `ExcludeNode` for the busy container. The generator now checks the platform filter, the language of a deferred popup declared below an ARIA-hidden wrapper, and the language of its field's text runs.
- `SendButtonProps::shortcut` defaults to none and is exposed while idle. Template Composer and Schedule Send pass Enter, Prompt Input uses its submit mode, and voice-first uses the default. The compiling red binary failed all three shortcut assertions in both modes: anonymous and voice-first Send reported Enter, and ModEnter reported Enter instead of Meta+Enter on this host.
- Empty and whitespace-only language strings inherit like `None`. Red in both modes: the emitted tags were `""` and `" \t\n"` instead of the parent's `fr`. The referee also generates blank tags.

GUI `access::` passed 73 tests in each mode. The final chatcn `it --no-run` build succeeded and the 11 selected scenarios passed in each mode.

`A11Y-SET-MEASURE mount_bindings=1 edit_bindings=1 setter_bindings=0`.

The scoped check passed motion, API snapshots and fixtures, doctests, workspace type checking, formatting, GUI and shadcn Clippy, and scoreboard ratchets. Chatcn Clippy failed on 47 diagnostics in unclaimed commerce and safety files, filed as #652 under CHECK-GREEN. See `a11y-set-r2-check.log` and `a11y-set-r2-chatcn.log`.
