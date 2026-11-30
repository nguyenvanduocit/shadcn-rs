# GUI-TEXT-INPUT round 3 · Codex

**PASS. Both round-2 IMPORTANT findings are FIXED.**

| Repro | Plain and cold result |
|---|---|
| `blur_in_handler_still_bubbles_to_ancestor` | FIXED. After the field blurred on Escape, its ancestor received the key once and the text stayed `a`. |
| `blur_in_handler_still_reaches_window_listener` | FIXED. The window listener received the key once and the text stayed `a`. |
| `public_key_continuations` | FIXED. The original external repro failed to compile with E0599 for both `InputState::key_repeated` and `InputState::key`. Production key and repeat dispatch go through `Pipeline::route_key` at `app.rs:859`. |

**D141.** In `crates/gui/src/interact.rs:3694`, `begin_key` records each target and ancestor index and NodeId before invoking the focused handler. At line 3720, `finish_key` validates indices by ID and resolves misses in one scan. It skips missing, hidden, disabled and modal-blocked entries. A failed target check suppresses the edit (including paste) and Enter/Space activation. Surviving ancestors keep their original order, Escape reaches the current layer, the floor skips already captured nodes by their resolved indices, and window listeners remain reachable. Tab uses the current focus.

**Coverage.** The scenarios at `crates/gui/tests/text_input_mode.rs:174` and line 271 cover A1–A7, including dialog dismissal, Tab after a focus move, removal of the target or its parent, replacement-button activation and a single floor call. The seeded generator at line 382 exercises removal and focus transfer against expected handler sequences. The implementation report records that the current-focus mutant called the wrong parent on seed 0. That temporary mutant was removed, so its failure is documented rather than independently rerun in this read-only review.

All 8 permanent scenarios, 75 tests matching `interact`, and 16 matching `edit` passed both plain and with `GUI_COLD_CHECK=1`. Deleted the temporary repro file `crates/gui/tests/poc_codex.rs`.
