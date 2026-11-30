# GUI-RESTYLE round 2 · Claude verify · PASS

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its repro `crates/gui/tests/repro_claude_rs2.rs`.

## Repro results

Each repro is a 12 px row with an `on_unmounted` counter under `show` and a 2000 ms fade. The four values are:
1. unmounts on the first exit frame;
2. `moving` set on that frame;
3. unmounts at 1999 ms;
4. unmounts at 2001 ms.

Results are identical plain and cold.

| Item | Result | Values |
|---|---|---|
| Codex 1: an exit supplied by a parent | FIXED | direct (0, true, 0, 1) and supplied (0, true, 0, 1) |
| Codex 2: an identity restyle | FIXED | plain (0, true, 0, 1) and identity (0, true, 0, 1) |
| An exit on a grandchild inside a deferred layer | FIXED | (0, true, 0, 1) |

## D144 conformance: FIXED, by reading the code

- **Commit only nominates the row.** `may_exit` is at `presence.rs:40` and is called through `row_may_exit` (`control.rs:753`/`:851`). The row then waits with `until = None` (`control.rs:456`).
- **Layout reports per owner.** `report_exit_visibility` and `resolved_exit_duration` (`write.rs:183-238`) walk the stamped roots and `ex.layers`, and read the style from before the layer.
- **No exit means the row ends in the same frame** (`end_hidden_exits`).
- **`leave_style` is pure.** It runs after `resolve_style`, on a copy, only when the row is held (`patch.rs:927-930`).
- **`leaving_copy` no longer writes motion.**
- **The cold build copies the ledger.**

## Trackers and generator

**Trackers: FIXED.** The tracker tests pass plain and cold.

**Generator: FIXED by reading.** The broken variants were not rerun, because that would mean editing source. The engineer's report shows both failing.

## Runs

Each plain and with `GUI_COLD_CHECK=1`:

| Test | Result |
|---|---|
| `restyle` | 13 |
| `seeded` | 11 |
| `--lib binding` | 29 |
| `--lib component` | 120 passed, 1 ignored |
| `--lib presence` | 16 |

Classes probed: 15, 3/19, cold equality.
