# GUI-TEXT-INPUT round 2 · Claude verify · FAIL

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its check file `crates/gui/tests/poc_claude_ti.rs`.

The round-1 items are fixed. The round-2 change itself introduced a new IMPORTANT finding.

## Round-1 items

1. **Codex IMPORTANT: FIXED.**
   - The `lock_during_keydown` repro passes plain and with `GUI_COLD_CHECK=1`, and the text stays `a`.
2. **Continuation rule: FIXED for the default edit.**
   - Keys and key repeats go through `Pipeline::route_key` (`app.rs:859`). It calls `begin_key`, then `refresh`, then `finish_key`.
   - `finish_key` checks again that the node ID, focus, visibility, disabled state and modal reach are unchanged (`interact.rs:3678-3705`).
   - Paste (`interact.rs:4168`) is part of the same edit, so the same check covers it.
   - IME commit runs no field callback between `refresh` and the edit.
   - The test `keydown_cannot_edit_a_locked_removed_or_newly_focused_field` covers lock, a focus move and a removed field, each for a key and a repeat.
3. **NITs: FIXED.**
   - `set_value_immediately_after_lock_is_refused` is added, with a guard at `interact.rs:3852`.
   - The fallback for a closure that panics on its first run is documented in the `element.rs` rustdoc.

## New IMPORTANT (class 2, caused by round 2)

**The finding.** When the check fails, `finish_key` returns `Outcome::default()` at once (`interact.rs:3700-3702`). That drops the whole key, not just its default edit.

**The cause.** Suppose a focused node's handler blurs the node or moves focus, then returns false. Nothing after that handler runs:
- the ancestor chain;
- Escape to the layer;
- the floor root;
- the window listeners;
- Tab;
- Enter/Space press.

Before round 2 the key kept going through the chain, as a DOM event keeps the path it had at dispatch.

**A realistic case.** A field that blurs itself on Escape inside a dialog: the dialog no longer closes.

**Repro run.** A field's handler calls `field.focus.blur()` on Escape and returns false. Both checks failed, plain and with `GUI_COLD_CHECK=1`:
- `blur_in_handler_still_bubbles_to_ancestor`: the parent's `on_key_down` never runs.
- `blur_in_handler_still_reaches_window_listener`: `on_window_key` never runs.

**Fix direction.**
- A failed check should block only the default edit (`self.edit`), and possibly the press. It should not block the dispatch chain.
- Add a test for Tab after a handler that moves focus.

## Narrow runs

Each plain and with `GUI_COLD_CHECK=1`:
- `text_input_mode`: 6/6
- `--lib interact`: 75/75
- `--lib edit`: 16/16

Classes probed: 2, 6, 8, 13.
