# GUI-TEXT-INPUT round 1 · Claude · PASS

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its check file `crates/gui/tests/repro_claude.rs`.

No IMPORTANT findings.

## Code read

- Every input, including AccessKit actions, goes through `Pipeline::route`, which calls `refresh()` first (`app.rs:817`).
- Keys and IME commits are blocked when read-only (`interact.rs:4042`; `ime` via `mode.composes()`). SetValue is checked again at dispatch (`interact.rs:3813`).
- AccessKit derives its read-only state, actions, role and value from the resolved frame mode (`access.rs:945`, `:1003-1008`, `:1279`).
- There is no ReplaceSelectedText, undo/redo, drag-drop text or surrounding-text path to check.

## Checks

All passed, plain and cold:

| Check | Result |
|---|---|
| Panic before the next frame | The field stays locked; the key and the IME commit are rejected |
| Compose, lock, then commit and SetValue with no frame between | Rejected; no preedit left |
| Multiline and password toggles | Width and height equal a fresh mount with the same settings |
| `text_input_mode` | 4/4 |
| `--lib edit` | 16/16 |
| `--lib interact` | 75/75 |

## NIT

- The SetValue assertion in `text_input_mode.rs` runs after a frame, so it doesn't test the "before the next frame" case. The reviewer's check 2 covers it.
- If a closure panics on its first run, `input_setting` falls back to the earlier fixed value. That's harmless, but undocumented.

## OUT-OF-SCOPE (filed, owner K8)

`PhaseBinding::evaluate` (`layout/binding.rs` ~320) never calls `count_binding`. Input, layer, tab and position closure runs therefore never show in the `bindings` measure, so a per-frame re-run regression would be invisible to `score.py --measure`.

Classes probed: 1, 2, 6, 8, 10, 11, 13.
