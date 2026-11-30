# GUI-TEXT-INPUT r2: fix brief (orchestrator, 2026-11-30)

Round 1 was split:
- Codex: FAIL, 1 IMPORTANT (`docs/m10/gui-text-input-r1-codex.md`).
- Claude: PASS (`docs/m10/gui-text-input-r1-claude.md`).

This is an engine-lane task, cap 3, now in round 2. Give each fix a test that fails without it, run plain and with `GUI_COLD_CHECK=1`.

## 1. A keydown handler that sets read-only and returns false still inserts (Codex, class 2)

**Problem.** `InputState::key` keeps a snapshot from before the focused handler ran.

**Fix.** Your plan:
- split the focused handler from its default-edit continuation;
- refresh between them when the handler wrote state;
- before the default edit, revalidate that the original target is still focused, still the same node and still editable, for repeats too.

Prefer one rule for every default action after a handler (key, IME commit, paste), not a special case for keys.

**Tests.**
- Codex's repro: `a` must stay `a`.
- A handler that moves focus to another field: the default edit must not land in either field.
- A handler that removes the field.

## 2. NITs (Claude)

- Add the "SetValue before the next frame" case to `text_input_mode.rs`.
- Document the fallback when a closure panics on its first run.

## Out of scope here

PhaseBinding runs are not counted in `bindings`. That is filed separately, and a performance-DX decision is pending. Do not change counting in this round.

## Rules

- Claims: `app.rs` has been added.
- Keep GUI-ATTR-LABEL's hunks separate.
- Run `cargo check` after each edit.
- Run only what you touched, plain and cold:
  - `text_input_mode`;
  - `--lib interact edit`.
- Then run `python3 tools/score.py --measure`.
- Add a "Round 2" section to the report and reply. Don't commit.
