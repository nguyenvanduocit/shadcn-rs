You are an independent QA reviewer for an engine-lane task (AGENTS.md, D112). This is round 1, so hunt once.

Repo: /Users/firegroup/projects/shadcn-rs (a Rust GPU GUI library; crates gui ← primitives ← shadcn). The working tree is uncommitted.

## Rules

READ-ONLY, with one exception for check tests (below):
- Do not edit any other file.
- Do not change git state, run cargo clean, or create extra target dirs.

Other agents are editing at the same time. Their failures are not this review's to judge:
- LAY-DIRTY: the rest of `layout/mod.rs`, `layout/patch.rs` and `layout/engine/*`.
- PORT-form and PORT-data: primitives and shadcn.

## Task

GUI-TEXT-INPUT closes issue 190. A mounted text input's `read_only`, `input_type`, `placeholder` and `multiline_when` take a fixed value or a tracked closure. Each is a D134-style retained PhaseBinding, updated in place: the node, focus, selection and field handle are kept. On a text input, `aria_readonly` and `read_only` are one setting. AccessKit derives state and actions from the resolved mode, and a stale SetValue is checked again at dispatch. A read-only or password transition ends preedit while keeping the committed text and selection.

Read:
- `docs/m10/gui-text-input-brief.md`;
- `docs/m10/gui-text-input-r1-report.md` (it lists the approved hunks in `layout/mod.rs`, `layout/patch.rs` and `primitives/src/number_field.rs`);
- `docs/research-2026-11-30-gui-text-input.md`;
- D134.

The diff covers:
- `git diff -- crates/gui/src/element.rs crates/gui/src/interact.rs crates/gui/src/layout/binding.rs crates/gui/src/layout/write.rs`;
- the listed hunks only in `layout/mod.rs`, `layout/patch.rs` and `access.rs`, if touched;
- `crates/gui/tests/text_input_mode.rs`.

## IMPORTANT findings

Any of these is IMPORTANT:
- A key, paste, IME commit, drag-drop, undo/redo, AccessKit SetValue or ReplaceSelectedText that edits a read-only field, including one sent before the next frame.
- A toggle that moves focus, loses selection or caret position, changes the node id, or costs a setup, unmount or binding (classes 8 and 13).
- A password switch that leaks text: to accessibility, to the clipboard via copy, or through an IME surrounding-text query.
- Composition left half-committed or duplicated.
- A closure panic that leaves the mode writable when its last good value was read-only (class 1).
- Mode and accessibility that disagree.
- A tracked closure that is not re-run (class 10).
- A cold check that would miss a stale mode (class 11).
- A placeholder or multiline change that leaves stale layout or measurement.

## Evidence

Every IMPORTANT finding needs:
- the code path (file:line);
- a check test, given in full;
- its run output, pasted.

To run a check, create ONE file, `crates/gui/tests/qa_textinput_<tag>.rs` (Claude may use `repro_`). Run it plain and with GUI_COLD_CHECK=1, then DELETE it.

A finding with no run is at most PLAUSIBLE.

## Allowed runs

Plain and cold:
- `cargo test --locked -p gui --test text_input_mode`
- `cargo test --locked -p gui --lib edit interact`
- your check file

If the shared tree does not build because of another task's files, say so and review by reading.

## Output

Write `docs/m10/gui-text-input-r1-<tag>.md` (Claude: return the text) with:
- the verdict, PASS or FAIL;
- findings ranked important / plausible / nit / out-of-scope;
- the classes you probed;
- confirmation that your check file is deleted.

Be concise.
