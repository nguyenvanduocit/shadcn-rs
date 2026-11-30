# GUI-TEXT-INPUT round 3 · Claude verify · PASS

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its check file `crates/gui/tests/repro_claude_ti3.rs`.

## Round-2 findings

**1. Claude r2 IMPORTANT: FIXED.** All passed, plain and cold:
- `blur_in_handler_still_bubbles_to_ancestor`: the parent's `on_key_down` runs and the text stays "a".
- `blur_in_handler_still_reaches_window_listener`: `on_window_key` runs.
- `blur_on_escape_closes_dialog`: `on_dismiss` fires, no layers stay open, and the text stays "a".
- Typing "x" reaches the parent and the window listener, and the text doesn't change.
- Tab after a focus move: covered by `TabFromOther` in `text_input_mode`.

**2. Codex r2 IMPORTANT: FIXED.**
- `InputState::key` is now a private test helper (`interact.rs:3686`).
- The `compile_fail` doctests at `interact.rs:978` and `:982` pass.
- `route_key` (`app.rs:859`) is the only caller of `begin_key` and `finish_key`, both `pub(crate)`.

## D141 conformance

- `begin_key` (`:3694`) captures `(index, NodeId)` for the target and its ancestors before user code runs.
- `finish_key` (`:3720`) checks each captured index first, then makes one pass over the nodes for the misses.
- The liveness check (`:3745`) covers presence, shown, disabled and modal reach.
- Tab starts from the current focus (`:4090`).
- A failed target check blocks only the text edit, paste and the Enter/Space press.
- Ancestors are called in the captured order. Escape, the floor and window listeners read the refreshed frame.
- Tests A1–A7 exist, and the generator `mode_steps` picks RemoveParent, RemoveField and FocusOther.

## NIT

- The floor chain dedupes by resolved index, not by NodeId. The result is the same.
- **Long-term:** the generator's referee is a fixed expected-handler table per variant. It is not computed from the captured path minus the removed nodes. The current-focus mutant was a one-off check, not a permanent test. Filed as an issue.

## Narrow runs

Each plain and with `GUI_COLD_CHECK=1`:

| Test | Result |
|---|---|
| `text_input_mode` | 8/8 |
| `--lib interact` | 75/75 |
| `--lib edit` | 16/16 |

Classes probed: 2, 6, 8, 13.
