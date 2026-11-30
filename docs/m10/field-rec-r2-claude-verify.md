# FIELD-REC r2: Claude verify (reviewer subagent, 2026-11-30)

**PASS.** All nine round-1 Claude items are FIXED, and no new IMPORTANT defect was found in the changed lines.

The reviewer's repro tests (five tests) passed plain and with `GUI_COLD_CHECK=1` and were then deleted. Other runs, all green plain and cold:
- `field::` unit tests: 14
- `field_log`: 6
- `field_incidents`: 5

| Item | Verdict | Evidence |
|---|---|---|
| L1 retention | FIXED | `field.rs:564-585` skips a session only when all its signatures are at quota. Live repro: 1 panic+hang session, then 2 hang sessions: 3 kept. |
| L2 slow-input budget | FIXED | `HOP_BUDGET` = 50 ms (`field.rs:890`, checked at `window.rs:1210`). 120 paced and 120 unpaced bursts: 0 incidents. |
| L3 unbounded join | FIXED | `window.rs:985-996` bounds the waits (45 ms UI, 80 ms recorder) and writes `cut`. Drop took 63.6 ms (67.2 ms cold) during a 3 s handler. |
| P1 incident flood | FIXED | 1,280 duplicate-key reports, then a panic: 1 duplicate line, count 1279, no `lossy`, panic line present. |
| Machine-independent signatures | FIXED | `signature_path` (`field.rs:116-132`); `panic_signature_ignores_machine_prefix`. |
| Paste / `Key::Dead` redaction | FIXED | The writer clears the paste text (`input_log.rs:1782`) and replaces dead keys (`:1761`). The live file has no raw text. |
| Allocation on the live path | FIXED | `ui_loop` + `Live::frame`, 600 frames: off/on/off totals are equal. |
| Digest mutant | FIXED | Two real field streams are compared; pinned digest `b399a6f76351ca44`. |
| P4 a11y count | FIXED | `stage_access_nodes` (`app.rs:1862`); the unit test asserts `digest(7)`. |

NITs, filed to FIELD-REPLAY:
1. The "no recorder thread with field off" assertion cannot fail, because the probe makes no session when the config is `None`.
2. The digest mutant is caught only when `GUI_FIELD_EXPECT_SECOND_DIGEST` is set. Make the pin the default assertion.
3. The seeded integration referee still has no paste and no dead key; only unit tests cover them.
4. `signature_path` cuts registry paths to `src/...`, so two crates can share a location. Found by reading the code; no PoC.
