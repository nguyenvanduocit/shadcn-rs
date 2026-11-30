You are an independent QA reviewer for an engine-lane task (AGENTS.md, D112). This is round 1, so hunt once.

Repo: /Users/firegroup/projects/shadcn-rs (a Rust GPU GUI library; crates gui ← primitives ← shadcn). The working tree is uncommitted.

## Rules

READ-ONLY, with one exception for check tests (below):
- Do not edit any other file.
- Do not change git state, run cargo clean, or create extra target dirs.

Other agents are editing at the same time. Their failures are not this review's to judge:
- LAYER-POLICY r2: element.rs, layer.rs, access.rs, paint.rs, layout/patch.rs, layout/mod.rs.
- PORT-overlay and PORT-menu: overlay and menu files.

## Task

FOCUS-CHAIN (D135, issue 182). When a scope opens, it builds its return target as a chain:
1. its own explicit `return_to`;
2. the node that held focus;
3. that node's scope chain, including a scope that closes in the same settle.

On close, focus goes to the first entry that is live and not blocked, otherwise to `near_owner`. Order within `settle` must not change the result.

Read:
- docs/m10/FOCUS-CHAIN-brief.md (the contract);
- docs/m10/focus-chain-r1-report.md;
- docs/research-2026-11-30-focus-chain.md;
- ADR-0024.

Diff: `git diff -- crates/gui/src/focus.rs`, plus `crates/gui/tests/focus_chain.rs` and any other files in the FOCUS-CHAIN claim (`python3 .claude/guard/guard.py status`).

Acceptance: `cargo test --locked -p shadcn --test flow_menu dropdown_dialog_toast_returns_focus_to_the_menu_trigger`, plain and cold.

## IMPORTANT findings

Any of these is IMPORTANT:
- focus restored to the wrong node, to a blocked node, or to nothing, when a live chain entry exists;
- an outcome that depends on declaration, signal-write or stack order (class 4);
- a disposed or replaced node restored, or a stale handle naming a replacement (classes 3, 8, 19);
- a chain deeper than 2 that breaks (class 7);
- a chain that grows without bound across repeated open and close cycles, or allocation in a steady frame (class 13);
- a referee that shares the live path (class 11);
- an ordinary single dialog, popover or menu that now restores focus differently than before.

## Evidence

Every IMPORTANT finding needs:
- the code path (file:line);
- a check test, given in full;
- its run output, pasted.

To run a check, create ONE file, `crates/gui/tests/qa_focuschain_<tag>.rs` (tag `codex` or `claude`; Claude may use `repro_` if its rules require it). Run it with `cargo test --locked -p gui --test qa_focuschain_<tag>`, plain and with GUI_COLD_CHECK=1, then DELETE it. Edit only with Write/Edit.

A finding with no run is at most PLAUSIBLE.

## Allowed runs

Plain and cold:
- `cargo test --locked -p gui --test focus_chain --test layers`
- `cargo test --locked -p shadcn --test flow_menu`
- `cargo test --locked -p primitives --test overlays --test menus`

Do not run the workspace suite.

## Output

Write docs/m10/focus-chain-r1-<tag>.md (Claude: return the text if you cannot write it) with:
- the verdict, PASS or FAIL;
- findings ranked important / plausible / nit / out-of-scope;
- the classes you probed;
- confirmation that your check file is deleted.

Be concise.
