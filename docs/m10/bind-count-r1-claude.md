# BIND-COUNT round 1 · Claude · PASS

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its repro `crates/gui/tests/repro_claude_bc.rs`.

No IMPORTANT findings. The counter counts only real closure runs.

## Runs

Each plain and with `GUI_COLD_CHECK=1`:

| Test | Result |
|---|---|
| `bind_count` | 1/1 |
| `layer_policy` | 9/9 |
| `text_input_mode` | 8/8 |
| `--lib binding` | 29/29 |

## Checks

**Counting.**
- The counter comes after the cached-value return (`binding.rs:336`).
- A held binding (gone, frozen or failed) returns before `evaluate` (`binding.rs:283-287`, `patch.rs:243-253`, `write.rs:86-97`).
- `BINDINGS` is `engine_local [Fresh]` (`component.rs:1341`), so a cold rebuild never counts into the live frame.

**Repro.** `deferred_at` with a bound position, a bound layer and a bound `tab_after`, plus an unrelated signal:
- Steady frames and the unrelated change add 0.
- Over 200 seeded steps, the count equals the number of changed sources.
- A panicking run is held at 0, and its recovery adds 1.

**Generator.** `bind_count.rs` computes the expected count from the source values alone. With the counter removed, the lock step reports 0 against an expected 1.

**Increases.** All seven are real runs:
- dialog content layer on mount: `primitives/src/dialog.rs:484`;
- panel `deferred_at` position on menu open and submenu open: `shadcn/src/dropdown_menu.rs:426`.

menu/highlight stays at 4.

## Findings

1. **OUT-OF-SCOPE, filed (owner K8):** when a `deferred_at` moves from `InFlow` back to a layer, its layer and `tab_after` closures run again though their sources did not change. The cause is the inline copy, which clears `layer_read` (`patch.rs` ~1490-1500). The counter reports this correctly; the cost is in the engine.
2. **NIT:** the `bind_count.rs` generator covers only the input mode and the layer. It doesn't cover position, `tab_after` or the in-flow ↔ layer move.
3. **NIT:** if `Scenario::frame` panics out, that frame's binding count is lost. No measured interaction takes this path.
