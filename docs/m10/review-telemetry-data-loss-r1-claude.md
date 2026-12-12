# TELEMETRY-DATA-LOSS r1: Claude review (hunt)

**Verdict: FAIL.** There is one IMPORTANT finding, and it is in scope: the fix for 900 adds a loss.

## IMPORTANT

### I1. A clock jump forward dates the ledger in the future, and then all admission stops until real time reaches that date
**Class:** systemic. It is a variant of class 43 (a floor at the stored record) and class 37 (a latch that outlives
its reason).

**Code path:**
- `spool.rs:346`: `let (day, used) = if today > day { (today, 0) } else { (day, used) };`
- `spool.rs:351`: `write_day((day, after))` keeps the future day, and `used` never resets.
- `worker.rs:836`: `take_day` returns false, which becomes `Loss::Volume`.
- HEAD reset the ledger on any change of day, so this could not happen there.

**Effect:**
- Suppose a forward jump happens while a worker charges the shared ledger. Examples: a user sets the date ahead, or
  NTP later corrects a wrong clock.
- After that, every worker of the install charges the future day.
- Once 125 MB is used, every log is dropped as volume until real time reaches that day, which can be a year away.

**Repro:** `crates/gui-telemetry/tests/repro_tdl_claude.rs`, now deleted.
- Setup: write `spool/volume` as `"<day> 131072000"`, then run `drop(Telemetry::start(config))` against a local 202
  intake, and count the session logs that arrive.

| Ledger day | Session logs arrived | Ledger after | Result |
|---|---|---|---|
| Yesterday | 1 | `20799 409` | as intended |
| 1 day ahead | 0 | `20800 131072000` | as intended (the 900 case) |
| 365 days ahead | 0 | `21164 131072000` | **fails**: expected 1 |

**Suggested direction (the engineer decides):**
- Keep the ledger's day only within plausible skew across midnight, for example `day <= today + 1`.
- Reset when the day is further ahead than that.
- Add the forward-jump case to `class43_a_stale_worker_cannot_reopen_todays_budget`.

## PLAUSIBLE (not run)

**P1. When another live worker evicts our window group, our ledger is never told.**
- Path: another worker's `make_room` (spool.rs:510-517) runs its own `Worker::reoffer` (worker.rs:889-892) with
  `ours` false.
- So the loss is counted in the evicting session's `pending_names`.
- But the owning live session's `holders` still count the definition, so it is never offered again.
- The conserve referee sums `pending_names` across sessions per seed, so this mis-credit passes.
- It needs two live workers sharing a folder, with the spool at its 50 MB cap.

**P2. A failed `rewrite` can take a definition off twice, or define it twice.**
- `repair_oversized` (worker.rs:1110-1111) calls `reoffer(&lost)` even when `spool.rewrite` failed.
- On the `apply_group` split path (worker.rs:1173-1181), the original replays on retry or exit.
- Result: a definition is delivered twice, or `pending_names` is over-counted. This happens only on a disk-write
  failure.

## NIT

**N1. `Rum::lost` and `commit_views` count differently.**
- `Rum::lost` takes off one per lost view line, while `commit_views` adds one per view per group (rum.rs:517-548).
- So a group holding two snapshots of one view takes off 2, which causes an extra re-snapshot.
- This wastes bytes but loses nothing.

**N2. The conserve generator does not exercise the view path.**
- It runs with `rum_application = None` (conserve.rs:500), so the seeded generator never covers the view
  re-snapshot path.
- It names only pages, not sites or signals.

**N3. A stale doc comment.** `measure.rs:60` still quotes 89,174 / 386,361 / 469,082.

## Brief items checked

**1. 901 coverage**
- Every in-process loss after admission takes the count down by one. The paths checked:
  - eviction and retirement;
  - 400/413 on a single group and on a split group;
  - the `submit` cut;
  - `repair_oversized`;
  - the close wait;
  - `Drop for Closed`;
  - several windows closed before one decision.
- Counts saturate at 0. A Retry never takes one off.
- A restarted worker counts dead sessions' definitions instead of offering them again.

**2. Sent twice or never**
- A delivered definition is never sent again, except under P2.
- View re-snapshots pair by view id. At close, the view is counted in `dropped.rum`.

**3. 900**
- The original two-Spool repro passes.
- The forward-then-back clock case is I1.

**4. 902**
- `send_incidents` runs after both window tiers and before RUM (D326 tier 3).
- `finish` runs `collect_incidents` and then `send(true)`, so incidents are not lost at exit.

**5. #1078**
- It predates this task, and this task adds no lock attempts per wake.
- Repro attempt: 1,500 lone-worker starts, each in its own folder, while another thread spawned `/usr/bin/true`.
- Result: 0 session logs lost, with or without the spawning. Not reproduced end to end on macOS.

**6. Measures**
- The reason for the byte drop holds.
- D388 gates determinism and "all 7,200 frames within the share", not exact bytes. Only the doc comment and the
  `measures.tsv` row need a refresh.

**7. Referee independence (class 11)**
- The Python decoder shares no code with the encoder.
- The broken variant is `#[cfg(test)]` only.
- The referee's weakness is the per-seed sum (P1).

## Proposed new class
"A floor that trusts a record written by a clock that can jump."
- **The question:** when a value is floored at a persisted record so it never moves back, can a record written by a
  clock that later jumps back hold the floor until real time reaches it?
- **The bound:** is the floor limited to the skew it was meant to absorb?
- **Example:** I1.

## Runs
- `worker::reoffer`: 6/6.
- `class43_a_stale_worker_cannot_reopen_todays_budget`: 1/1.
- The repro file is deleted.

## Round 2 verify (Claude, same agent)

**Verdict: PASS.**

**I1: FIXED.**
- spool.rs:394-395 keeps the ledger's day only when it is today or tomorrow. Class 48 is at failure-classes.md:292-300.
- The repro rerun gives:

  | Ledger | Arrived | Ledger after |
  |---|---|---|
  | 365 days ahead | 1 | `20799 409` |
  | 2 days ahead | 1 | — |
  | 1 day ahead | 0 | kept |
  | yesterday | 1 | — |

- `class48_a_ledger_dated_past_tomorrow_resets` passes 1/1.
- A jump of exactly one day can still hold the budget for up to one day. That is the skew the floor is meant to absorb.

**P2: FIXED.**
- A loss is counted only after a successful rewrite: `apply_group` (worker.rs:1311-1321) and `repair_oversized` (worker.rs:1209-1252, which works on a copy).
- The rest is at-least-once delivery when the disk refuses the write. D322 documents that, and the investigator dedups by event key. Accepted.

**P1: ACCEPTED as #1081.**
- Another session's definitions are counted in the retirement commit.
- Offering them again across processes would need a ledger shared between processes.

**N1: FIXED.** `Rum::lost` now takes one off per distinct view per group, the same unit as `commit_views`.

**N2: FIXED.** RUM runs on the odd conserve seeds.

**N3: FIXED.** The doc numbers are updated.

**Referee:**
- Still independent: `names_referee`, `defined_twice` and `orphan_actions` read only what arrived. Page ids come from the Python decoder.
- All 4 broken variants are caught.
