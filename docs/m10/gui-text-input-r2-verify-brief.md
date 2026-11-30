# GUI-TEXT-INPUT round 2: verify only

This round checks fixes. Do not hunt for new problems; that happened in round 1.

## Read

- `docs/m10/gui-text-input-r2-brief.md`: what was asked.
- `docs/m10/gui-text-input-r1-report.md`, section "Round 2": what changed.
- `docs/m10/gui-text-input-r1-codex.md` and `docs/m10/gui-text-input-r1-claude.md`: the round-1 findings.

## Check

1. **Codex IMPORTANT.** A keydown handler sets the field read-only and returns false. The key must not be inserted. Rerun your own repro, or the round-1 one, plain and with `GUI_COLD_CHECK=1`, and mark it FIXED or NOT FIXED.
2. **Continuation rule.** The default edit after a handler must not land in another field or in a removed field. That covers key, key repeat, IME commit and paste.
   - Confirm that the code applies one rule to all of these.
   - Confirm that the tests exercise the cases.
   - Report any default-edit path that skips the revalidation.
3. **NITs.**
   - `text_input_mode.rs` has a "SetValue before the next frame" case.
   - The fallback when a closure panics on its first run is documented.

## Rules

- Read-only: edit no source.
- Name a repro file `crates/gui/tests/poc_<tag>.rs`. Delete it before you reply.
- Run only narrow tests:
  - `cargo test -p gui --test text_input_mode`;
  - `cargo test -p gui --lib interact` and `--lib edit`;
  - each plain and with `GUI_COLD_CHECK=1`.
- Verdict: PASS, or FAIL with the item that is NOT FIXED, its code path and the repro that was run.
- Do not raise a new finding unless the round-2 change itself caused it.
