# FIELD-DELTA-MEASURE r3, Codex verify (copied by the orchestrator)

PASS. The r2 regression, where a profile pause renumbered a live window, is FIXED. Three filtered tests ran on macOS
and all passed.

| Check | Result |
|---|---|
| The r2 repro: the same window and feed across a pause | `[1, 1]`. The window kept its number. |
| Pause in window A, resume in window B | Frames from A, B, B, A carried `[1, 2, 2, 1]`. |
| D300 paired allocations | On and off were both `[13, 12, 12, 14, 13, 12, 12, 12]` in both runs, so the difference is 0. |

The temporary repro file was removed.
