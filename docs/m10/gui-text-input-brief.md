# GUI-TEXT-INPUT brief (orchestrator, 2026-11-30)

This is an engine-lane task (D112), cap 3. It closes issue 190 (from PORT-form) and unblocks the form family's live read-only and disabled states.

**Goal.** A mounted, focused text input changes its edit mode in place. The node, focus, caret, selection, composition and model all stay the same. This covers:
- read-only;
- the input type (text and password);
- the placeholder;
- any other construction-only `TextInput` setting you find, such as multiline. If one of them must stay fixed, say so in the report.

**Precedent.** D134 (LAYER-POLICY) did the same for a layer policy: `Node::layer` takes a value or a tracked closure, with a retained binding that writes in place. Use the same mechanism here. Do not invent a new one.

## Rule

1. `read_only`, `input_type` and `placeholder` take `IntoValue<T>`, a value or a tracked closure. The closure is read under the node's tracker. A change writes the field in place. It never sets up the node again, and it never moves focus.
2. The edit handler (`interact.rs:4039`) reads the current mode. A change takes effect on the next input event, with no frame of delay.
3. Switching to read-only keeps focus and selection. The caret is hidden and copy still works. Switching back restores editing at the same selection.
4. Switching to password keeps the text, shows bullets, and ends any active composition cleanly. Switching back shows the text.
5. `aria_readonly` and the edit mode cannot disagree: one setter drives both.

## Code

- `element.rs:741` (`InputMode`)
- `element.rs:2243` (`read_only` setter)
- `element.rs` `input_type`
- `interact.rs:4039`

The retained binding follows `layout/binding.rs` (`LayerBinding` and `TabBinding`).

## Acceptance

- Issue 190's repro (in `docs/m10/port-form-r1-report.md`) passes plain and with `GUI_COLD_CHECK=1`, through the real edit-mode binding.
- The node id is the same before and after.
- `bindings`, `setups` and `unmounts` are 0 for a mode toggle.

## Failure classes

Write red tests first, in `crates/gui/tests/text_input_mode.rs`:
- 1: the closure panics, and the last good mode stays.
- 2: the closure writes a signal.
- 6: value then closure.
- 8: identity across the toggle.
- 10: read-only turned on while composing.
- 11: the cold check compares the mode.
- 13: a toggle costs O(1).

## Generator

Add an input-mode step to the reactive or dispatch generator: random toggles interleaved with typing, judged against a cold rebuild and an independent model of the text.

## Peer research

Write `docs/research-2026-11-30-gui-text-input.md`, short:
- how Chromium handles `readonly` and `type` changes on a focused `<input>` (it keeps focus; selection on a type change);
- Masonry or Xilem's text input;
- where each breaks.

## Claims and rules

**Claims.**
- `crates/gui/src/element.rs`
- `crates/gui/src/interact.rs`
- `crates/gui/src/layout/binding.rs`
- `crates/gui/src/layout/write.rs`
- `crates/gui/tests/text_input_mode.rs`
- the research note
- `docs/m10/gui-text-input-r1-report.md`

LAY-DIRTY holds `layout/mod.rs` and `layout/patch.rs`. If you need a field on `Extra` or a held value, as TAB-AFTER-REF did, ask me. You may then make small hunks there.

**Rules.**
- Run `cargo check -q --locked -p gui` after every edit, and keep the tree compiling. Five agents build from it.
- Run only what you touched, plain and cold.
- Then run `python3 tools/score.py --measure`.
- Don't commit. Write the report, then reply in a few lines.
