You are an independent QA reviewer for a port-lane task (AGENTS.md D112). Repo: /Users/firegroup/projects/shadcn-rs (a Rust GPU GUI library; crates gui ← primitives ← shadcn). The working tree is uncommitted.

## Rules

READ-ONLY, with one exception for check tests (below):
- Do not edit any other file.
- Do not change git state, run cargo clean, or create extra target dirs.

Other agents are editing at the same time. Their failures are not this review's to judge:
- PORT-overlay: overlay primitives and shadcn files, `callbacks.rs`, `initially_open.rs`, `tools/measures.txt`.
- LAY-DIRTY: gui `layout/*`.
- TAB-AFTER-REF: gui `element.rs`, `layer.rs`, `focus.rs`, `frame.rs`, `component.rs`, `write.rs`, `binding.rs`.

PORT-menu's navigation uses TAB-AFTER-REF's new `Deferred::tab_after(NodeRef value or closure)` (D137/D138). That API is uncommitted engine work, reviewed separately. Judge only PORT-menu's use of it.

## Task

PORT-menu round 1 ports the menu family to run-once, `Lay` and K6 typed parts (family legacy sites → 0):
- primitives: menu, dropdown_menu, context_menu, menubar, navigation_menu, toolbar;
- shadcn: context_menu, dropdown_menu, menubar, navigation_menu, plus the docs pages and app examples.

**Files.**
- Report: `docs/m10/port-menu-r1-report.md`.
- Claimed files: the PORT-menu row of `python3 .claude/guard/guard.py status`. Review only the diff in those files.

**S9C's values.** `crates/shadcn/src/navigation_menu.rs` carries two styling values from S9C, a separate styling task: list `gap-0` and link `p-2`. Both must be kept.

## IMPORTANT findings

Rank a finding IMPORTANT only if it is one of these:
- A component whose output a user would see changed: style or geometry against its Vega floor, or a lost behaviour (focus, keyboard, typeahead, submenu, a11y role or relation, disabled, Tab order).
- A value read once at setup that must follow a signal (class 18).
- A remount or lost state on update, such as the navigation viewport switching triggers.
- A part that compiles under the wrong parent when K6 says it must not.
- A ported test that no longer proves what the old one proved, or a deleted test.
- A scoreboard ratchet or measure REGRESS.
- A public API shape that blocks the final design.

## Evidence

Every IMPORTANT finding needs:
- the code path (file:line);
- a check test, given in full;
- its run output, pasted.

To run a check, create ONE file, `crates/shadcn/tests/qa_portmenu.rs` (or `crates/primitives/tests/qa_portmenu.rs`), run it, and DELETE it before you finish.

A finding with no run is at most PLAUSIBLE.

Other findings:
- A legacy-only defect is OUT-OF-SCOPE, noted as "bridge, K8".
- An engine contract gap is OUT-OF-SCOPE; name its owner.
- A sub-visible numeric difference is a NIT.

## Allowed runs

Plain and with `GUI_COLD_CHECK=1`:
- `cargo test --locked -p primitives --test menus`
- `cargo test --locked -p shadcn --test flow_menu --test menus_focus --test menus_direction --test parts_need_roots`

Also allowed:
- `cargo test --locked --release -p shadcn --test menu_measure -- --ignored --nocapture --test-threads=1`
- `python3 tools/score.py`
- `crates/shadcn/verdict/run.sh` on one or two menu demos, if needed

Do not run the workspace suite.

## Output

Write `docs/m10/port-menu-r1-codex.md` with:
- the verdict, PASS or FAIL;
- findings ranked important / plausible / nit / out-of-scope;
- the classes you probed;
- confirmation that your check file is deleted.

Be concise.
