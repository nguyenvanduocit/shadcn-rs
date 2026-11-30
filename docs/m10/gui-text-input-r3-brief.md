# GUI-TEXT-INPUT r3: fix brief (orchestrator, 2026-11-30). This is the last round (cap 3).

## Round 2 verify

Both reviewers returned FAIL:
- Codex: `docs/m10/gui-text-input-r2-codex.md`
- Claude: `docs/m10/gui-text-input-r2-claude.md`

The round-1 IMPORTANT finding and both NITs are FIXED. Two findings remain. Each fix needs a test that fails without it, run plain and with `GUI_COLD_CHECK=1`.

## 1. A failed check drops the whole key (Claude, IMPORTANT, class 2, caused by round 2)

**The bug.** `finish_key` returns `Outcome::default()` as soon as the check fails (`interact.rs:3700-3702`). A handler that blurs its own field or moves focus and returns false therefore stops the whole key. These never see it:
- ancestors;
- the layer's Escape;
- the floor root;
- window listeners;
- Tab;
- Enter/Space press.

Example: a field blurs itself on Escape inside a dialog, and the dialog stays open.

**Rule.** The dispatch path is fixed when dispatch starts, as in the DOM. A failed check skips only the target's default action: the text edit and paste, and possibly the press on a node that is gone. Bubbling to ancestors, the layer, the floor root, window listeners and Tab navigation still run.

Tab goes from the current focus, as in browsers. Write down the rule you choose in the report.

**Tests.** Use Claude's two repros. A blurred field on Escape:
- the parent's `on_key_down` runs;
- `on_window_key` runs;
- the dialog closes.

Also test Tab after a handler that moves focus. For each case, the field's text is unchanged.

## 2. Public `InputState::key` and `key_repeated` skip the refresh (Codex, IMPORTANT)

**The bug.** `interact.rs:3641` and `:3650` call `begin_key` and then `finish_key` on the same stale frame. Codex's direct-dispatch repro gives `ax`.

**Callers.** Outside `interact.rs`, nothing calls `InputState::key` or `key_repeated`. The `select_lists`, `tree` and `command` hits are different methods; only the unit tests in `interact.rs` use these.

**Fix.** Use the final shape, without backward compatibility. Do not leave a public entry point that can skip the refresh. Make `route_key` the only way a key reaches a field, and either:
- make `key` and `key_repeated` `pub(crate)`, or
- move them to a test-only helper that runs the same begin, refresh and finish order.

Pick the simpler of the two. Adapt Codex's repro so it shows that no public path gives `ax`. If the repro no longer compiles, that is acceptable proof; say so.

## Rules

- Stay inside the claimed paths, and keep GUI-ATTR-LABEL's hunks separate.
- Run `cargo check` after each edit.
- Run only these tests, plain and cold:
  - `text_input_mode`;
  - `--lib interact edit`.
- Then run `python3 tools/score.py --measure`.
- Add a "Round 3" section to `docs/m10/gui-text-input-r1-report.md` and reply. Don't commit.
- This is the final round. If item 1 needs a dispatch redesign larger than splitting "skip default" from "stop dispatch", stop and say so. It will then go to the architect, not to another round.
