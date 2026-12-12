# TELEMETRY-DATA-LOSS r1: Codex review (paseo 298ca4f5)

**Verdict: FAIL**

## Findings

**1. IMPORTANT (#901): a split RUM group can deliver an orphan action.**
- Repro `poc_split_view`: one spooled view followed by 1,000 actions that reference it.
- The intake refused the 1,000-line prefix with HTTP 400 and accepted the suffix with 202.
- The intake received 1 action and 0 views.
- Cause: the rejection path keeps the suffix without checking whether its actions depend on a view in the refused
  prefix.
- Code: worker.rs:1163.

**2. IMPORTANT (#901): retiring a window can lose its definitions across a restart.**
- Repro `poc_crash_after_retire`:
  - Replay an earlier session's window that defines page 7, and answer it with a 400.
  - Exit the worker process after the group is gone.
- After the restart, the durable carry holds only `rejected 1`.
- Cause: the group retirement is committed before `reoffer` accounts for its definitions, and that accounting lives
  only in memory at first.
- Code: spool.rs:285, worker.rs:1151.

**3. IMPORTANT (#901): oversize repair can strip a whole names table without accounting for it.**
- Repro `poc_repair_names`: an oversized window with 6,000 page definitions.
- The intake accepted the repaired window with all 6,000 definitions removed. The carry holds only `cut 1`.
- Cause: the repair path returns early once `hard_stop` makes the line fit, so definitions removed from a line that
  survives never reach `reoffer`.
- Code: worker.rs:1096.

**4. IMPORTANT (#901): a delivered definition can be sent twice.**
- Repro `poc_replayed_definition`:
  - Force the suffix rewrite of a 1,001-line window group to fail.
  - Accept the first POST, return 500 on the suffix, then restart.
- The intake accepted page 7's definition twice.
- Cause: this is the existing at-least-once fallback. When the rewrite fails, the durable original still holds the
  prefix that was already acknowledged.
- So the handoff's unconditional "never sent twice" guarantee fails on this path.
- Code: worker.rs:1164.

**5. IMPORTANT (#902): one recorder incident can be delivered twice on the same wake.**
- Repro `poc_staged_incident_twice`: two attaches to the same reports directory are queued while the worker waits
  on its feed.
- The intake accepted two copies of the single incident.
- Cause: each directory message replaces the `Incidents` instance and its set of queued keys, while the first copy
  still waits in `incident_logs`.
- Normal shutdown does call `send(true)` after collection.
- Code: worker.rs:724, :772, :701.

**6. IMPORTANT (#1078): spawning unrelated child processes loses production events below the daily cap.**
- Repro `poc_spawn_loses_events`: one `Telemetry` worker takes 10,000 events while another thread spawns
  `/usr/bin/true`.
- Plain run: 687 volume drops, with 2,198,274 B charged against a cap of 131,072,000 B.
- Cold run: 298 drops.
- The nonblocking lock and its denial path both predate this diff.
- This change adds no lock attempt on an ordinary successful admission, but a re-offered line does need another
  charge.
- Codex's advice: keep #1078 in this data-loss task.
- Code: spool.rs:333, worker.rs:836.

## Checks that held

**#900 midnight rollback:**
- The original two-Spool midnight repro passes.
- A ledger advanced two days, with both workers reading the earlier date, also passes.
- Code: spool.rs:739.

**Scripted-minute bytes:**
- The drop in bytes fits the names position now advancing at close.
- Production can drain several windows before one `send`, so "production bytes unchanged" holds only when each
  `send` follows one close.
- D388 gates repeatability and frame coverage within the budget.
- Updating the recorded baseline is performance-DX's job; the byte drop alone needs no new gate decision.
- Code: window.rs:1170, worker.rs:678.

**Referee:**
- The Python decoder is independent of the Rust encoder, and the broken variant exists only in tests.
- The referee checks page references against the set of delivered definitions.
- It cannot detect duplicate definitions, orphan RUM actions, or site and signal ids that never resolve.
- Code: conserve.rs:702, window.rs:1224.

The repro file is deleted.

## Round 2 verify (Codex, same agent)

**Verdict: FAIL.**

| Item | Status | Evidence |
|---|---|---|
| 1. Split RUM view | **FIXED** | 0 orphan actions; carry `rum 1001`. The cross-group case is #1080. |
| 2. Crash after retirement | **ACCEPTED** (bound in #1081) | carry `rejected 1` + `pending_names 1`. The session's own definitions are still re-offered from memory. |
| 3. Oversize repair | **FIXED** | carry `cut 1` + `pending_names 6000`. |
| 4. Replay after a refused rewrite | **NOT FIXED** | See below. |
| 5. Staged incident | **FIXED** | 1 copy arrives. |
| 6. #1078 | **FIXED** | 10,000 events with a spawning thread: 0 volume drops, plain and cold. |

**Item 4 in detail:**
- The delivery copy is real, and the investigator dedups it: `Store.fresh` returns `[True, False]`.
- The count bound fails. Setup: the group is kept immutable, the prefix is accepted, and the one-frame suffix is refused.
- What happens:
  - The worker counts the frame while the original file still exists.
  - After a restart, the removal succeeds, and the same frame is counted again.
  - The carry ends with two `rejected 1` and two `lost_frames 1` entries.
- The root cause: an empty rewrite reports success even when the removal fails (spool.rs:517, :633; worker.rs:1318).

## Round 3 verify (Codex, same agent)

**Verdict: PASS. Item 4 is FIXED.**
- The repro ran plain and with `GUI_COLD_CHECK=1`.
- While the group was immutable, it stayed on disk and the carry stayed empty.
- After a restart, with removal allowed, the carry held exactly `rejected 1` and `lost_frames 1`.
