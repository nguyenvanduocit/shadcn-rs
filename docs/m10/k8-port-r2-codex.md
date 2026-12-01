# K8-PORT round 2 — PASS

All five round-one findings are fixed. I rebuilt the five independent probes in `poc_k8_verify.rs` and ran them against the current checkout. Each passed plain and with `GUI_COLD_CHECK=1`. I also ran the eight ported test cases and the three deletion candidates by exact name in both modes. All 11 passed in each mode. The temporary probe file was deleted.

| Finding | Verdict | Original assertion verified in the port |
|---|---|---|
| Structural fault recovery | FIXED | A dynamic-view source panics after reading A. The caller catches the panic and the frame contains `["a 0", "b 1"]`. Updating A alone yields `["a 2", "b 1"]`. See `crates/gui/tests/dispatch_turn.rs:423`. |
| Write refusal before mutation | FIXED | The mount-time and invalidation-only cases each require the diagnostic to contain both `a render wrote live state` and `show`, then assert that the destination still holds zero. See `crates/gui/tests/components.rs:372`, `:403` and `:568`. |
| Same-frame sibling effect | FIXED | After B changes, its row setup creates an effect that writes A. One call to `frame` yields `["a 7", "b 7", "c"]`. The companion test also checks that the effect's write reaches layout in that frame. See `crates/gui/tests/components.rs:601` and `:477`. |
| Parent output after child effect panic | FIXED | The caller catches the child effect's panic, updates only the child's label, and checks the full output `["parent on", "child 1"]`. See `crates/gui/tests/components.rs:637`. |
| Cold checks after a dependency-free fault | FIXED | A show predicate panics before reading a signal. An independent bound-text sibling counts exactly three fork evaluations over the next three updates. See `crates/gui/tests/window_owns_work.rs:585`. |

## Deletion inventory

All three entries exercise legacy mechanics.

- `components.rs:220` checks that a parent style is reapplied when a mounted child rerenders and replaces its root. A run-once component retains the root box it builds at mount. The retained-box restyle cases remain at `components.rs:274` and `:305`. See ADR-0026, “A parent styles a child's root.”
- `components.rs:689` injects a panic during comparison of newly delivered props and verifies subsequent delivery to the same child. Run-once setup takes its inputs once. Its signature at `crates/gui/src/component/once.rs:27` has no app-props comparison or redelivery operation.
- `dispatch_turn.rs:464` checks parent advancement, child retention and later delivery without remounting across that same legacy prop comparison. The specific failing transaction exists only on the legacy path. The structural-source equivalent is covered at `dispatch_turn.rs:423`.

## Helper removal

The diff against HEAD in `crates/shadcn/src/part.rs` removes `bind_field`, `part_root` and `part_at` together with their documentation and unused imports. Every other definition is unchanged. After the edit, `flow_menu::command_k_opens_the_palette_and_enter_runs_the_action` passed plain and cold.
