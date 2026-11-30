# GUI-TEXT-INPUT round 3: verify only (last round, cap 3)

This round checks fixes. Do not hunt for new problems.

## Read

- `docs/m10/gui-text-input-r3-brief.md`
- `docs/m10/gui-text-input-r3-architect.md`: the D141 rule.
- `docs/m10/gui-text-input-r1-report.md`, section "Round 3"
- The round-2 findings in `gui-text-input-r2-codex.md` and `gui-text-input-r2-claude.md`

## Check

1. **Claude r2 IMPORTANT.** A handler blurs its own field or moves focus and returns false. The key must still reach:
   - the ancestors on the path captured at dispatch start;
   - the layer's Escape (the dialog closes);
   - window listeners;
   - Tab.

   The field text must stay unchanged. Rerun the blur repros (`blur_in_handler_still_bubbles_to_ancestor` and `blur_in_handler_still_reaches_window_listener`), plain and with `GUI_COLD_CHECK=1`. Mark each FIXED or NOT FIXED.
2. **Codex r2 IMPORTANT.** No public path may dispatch a key without the refresh. Rerun your `public_key_continuations` repro, or confirm it no longer compiles because the path is gone. Mark it FIXED or NOT FIXED.
3. **D141 conformance.**
   - `begin_key` captures `(index, NodeId)` for the target and its ancestors before any user code runs.
   - `finish_key` skips nodes that are not live (missing, hidden, disabled, or modal-blocked).
   - Only the text edit, paste and the Enter/Space press are blocked.
   - The floor chain dedupes against the captured path.
   - Tab starts from the current focus.
   - Tests A1–A7 and the generator mutant exist.

   Report any deviation, with its code path.

## Rules

- Read-only: edit no source.
- Name a repro file `crates/gui/tests/poc_<tag>.rs` and delete it before you reply.
- Run only narrow tests, each plain and with `GUI_COLD_CHECK=1`:
  - `cargo test -p gui --test text_input_mode`;
  - `cargo test -p gui --lib interact`;
  - `cargo test -p gui --lib edit`.
- Verdict: PASS, or FAIL with the item that is NOT FIXED, its code path and the repro that was run.
- Raise a new IMPORTANT finding only if the round-3 change caused it, and only with a repro that was run.
