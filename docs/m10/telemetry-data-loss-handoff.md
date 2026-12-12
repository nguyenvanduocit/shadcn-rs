# TELEMETRY-DATA-LOSS handoff (engine lane, cap 3)

**Task:** TELEMETRY-DATA-LOSS, from issue-burn queue task 16 (docs/m10/issue-burn-2026-12-11.md).
- Issues: 901 (the confirmed loss), and 900, 902, 903 in the same spool area.
- Canonical decisions:
  - D310: volume and daily cap.
  - D322: rejection policy per group.
  - D326: the daily admission order.
  - D327: an action is admitted with its view, both or neither.
  - D328: frames blob v3.
  - D330: telemetry wrap-up. No new FIELD features. The remaining value is "every frame on a busy minute, and no
    data loss". This task is only about data loss; do not add features.
  - ADR-0051 s4, s7, s14.
- Earlier work: docs/m10/handoff-field-send-c.md, docs/m10/field-send-c-r1-review-brief.md and
  docs/m10/field-send-c-r1-codex.md (the 900 repro is in the last one).

## Issues

**901 (long-term, confirmed loss): a lost group takes its name definitions and RUM view with it.**
- Name definitions and RUM views commit when the spool admits them (window.rs `Closed::admit_definitions`, rum.rs
  `commit_views`).
- A group can still be lost after that:
  - spool `make_room` evicts windows first;
  - a 400 or 413 retires a window group (worker.rs `apply_group`).
- The lost group takes its definitions or view with it, and they are never offered again. Later frames and actions
  of the session then reference ids or views the intake never got, and `dropped.pending_names` does not count them.
- **Goal:** a definition or view whose carrying group is lost before delivery is offered again with the next group
  that references it. If the bytes cannot be admitted at all, it is counted as dropped, by class. Delivered
  definitions are not sent twice.

**900 (minor, plausible): midnight ledger rollback across two Spools of one directory.**
- Let midnight = 2 * 86_400_000.
- `new.take_day(midnight, DAY_BYTES)` succeeds. Then `old.take_day(midnight - 1, 1)` may replace today's ledger, and
  `new.take_day(midnight + 1, 1)` should be false.
- Run the repro first. If it holds, the ledger must never move back to an earlier day.

**902 (minor): incidents are charged out of order.**
- `collect_incidents` (worker.rs, called from `deliver()` before `send()`) spools recorder incidents through
  `spool_logs`.
- So they charge the D310 daily ledger ahead of the window profiles of the same wake, outside D326's admission order.
- Put them in D326's order, or record in the handoff why incidents rank where they do. If the order itself needs a
  decision, ask the architect.

**903 (minor): four NITs from FIELD-DELTA.**
1. The window.rs chooser abandons a whole group when all 3 trial encodes overshoot a tiny remaining budget, though
   fewer records might fit.
2. incidents.rs trims incident blocks by raw size before the v3 blob size is known.
3. The Python decoder accepts non-canonical varints.
4. There is no Rust-side test of u64 wrap, 256 entries, or present members.
- Fix each, or close it with a reason a reviewer can check.

## How (engine lane, AGENTS.md)

**Before coding:**
- Research note `docs/research-2026-12-12-telemetry-data-loss.md`. It is short: how 2-3 peers resend dictionaries
  or definitions after a lost batch, for example OpenTelemetry exporters, Sentry envelopes and Datadog RUM view
  updates in references/. Use refx first.
- Write a red failure-class test for each class you touch (docs/failure-classes.md: loss and ordering classes, class
  26 if a UI-time judgement is involved), and show it fails on HEAD.

**Referee and gates:**
- The referee: an independent decoder of what the intake received. Every id or view that a delivered frame or
  action references was delivered or counted dropped.
- A test-only broken variant must show the referee catches the loss.
- Keep the measure gates: `gui-telemetry measure::` (release, plain and cold), the field_alloc 0 rule (D300), and
  the scripted-minute bytes of D388 unless a fix changes them on purpose (then say why).

**Rules:**
- Edit only with Edit/Write. No git writes. Nothing in /tmp. Prefix cargo with `SHADCN_RS_AGENT=TELEMETRY-DATA-LOSS`.
- Filtered tests only (D238), plain and `GUI_COLD_CHECK=1`.
- Run `tools/check.sh <your paths>` before handing back.
- Claimed: `crates/gui-telemetry/src`, `crates/gui-telemetry/tests`, this handoff and the research note. If you need
  more paths, ask the orchestrator.
- **Handback:** append a "Round 1 (engineer)" section here with:
  - a class → test table (red before, green after);
  - the referee and broken variant;
  - the results;
  - the merge paths;
  - a `contract-tests:` line.
- Do not request the merge yourself.

## Round 1 (engineer)

Research note: `docs/research-2026-12-12-telemetry-data-loss.md`. None of OpenTelemetry, Sentry or Datadog is in
`references/`, so the note uses the two closest peers that are:
- Perfetto's incremental state, seen through `references/mesa/.../u_perfetto_renderpass.h`. On any lost state it
  sends every definition again.
- WebRender's `Interner::reconcile_datastore`, a fix for a bug where the "sent" mark outlived its message. The fix
  reads the consumer's state.

The rule adopted counts carriers per definition. A definition is offered by one window at a time. Admission adds a
carrier. A decline, or a loss after admission, takes the carrier back, and at zero the definition is offered again.
A delivered group is never taken back. The gap neither peer covers: no full resend, and no read of the consumer.

### Issues

- **901 (fixed).**
  - **Name ledger** (`window.rs` `Ledger`/`Def`, shared by `Names`, `Closed` and the worker):
    - Each window's names delta starts where the previous window's ended.
    - `Closed::admit_definitions(n)` counts the definitions in the admitted prefix. It puts the rest back on the
      offer list.
    - A `Closed` dropped without a decision gives its definitions back (`Drop`).
  - **Loss points:** every loss after admission goes through `Worker::reoffer`. That is spool eviction and spool
    retirement (`spool::Put::retired`, new), a 400/413 in `apply_group`, the `submit` cut and `repair_oversized`.
  - **Definitions this worker cannot offer again** (another run's session) are counted in `dropped.pending_names`.
    The count is taken again after the close wait, for losses during it.
  - **RUM views:** `Rum::admitted_views` counts admitted snapshots per view. A view whose last admitted snapshot is
    lost is marked dirty, so the next action of it goes with a fresh snapshot (D327). A view no longer kept cannot
    be snapshotted again; its lost line is already in `dropped.rum`.
- **900 (fixed).** `Spool::take_day` never moves the ledger back to an earlier day. A worker whose clock still reads
  yesterday charges the ledger's day. The review repro now passes.
- **902 (fixed, rank recorded here).** `collect_incidents` only stages the recorder's incidents. They are admitted
  in `send()` after the window profiles and the detector/jank frames, and before RUM, app events and ordinary
  frames.
  - Why tier 3: each recorder incident is also sent as a RUM error (`collect_incidents` calls `rum.error`), so the
    log ranks with its RUM twin in D326 tier 3 (actions, errors, long tasks).
  - No new order decision was needed.
- **903:**
  1. **Closed, with a reason.** D328(7) allows at most 3 encodes per log. Records left out when all 3 trials
     overshoot are counted in `frames_unsent`, so nothing is lost silently. The conserve referee checks that every
     frame is accounted for. The case needs two overshoots in a row, at the tail of the share.
  2. **Fixed.** `Perf::capture` trims the incident by blob size only. Each retry keeps a proportional count of the
     newest frames, at least one fewer.
  3. **Fixed** in the test referee: `field_referee.py` `uint` rejects a padded varint. `tools/field_profile.py` is
     outside the claim, so it is filed as **#1079**.
  4. **Fixed.** New Rust round trip covering:
     - u64 wrap of frame, commit, t0 and present times;
     - frames of 256 and 255 entries;
     - presents.

     Members can only be built by gui (`PresentInput` is `non_exhaustive`). Real members already round-trip on the
     Rust side in `tests/send.rs::field_send_b_revisit_and_exact_input_membership`.

### Class → test (red on HEAD, green after)

| Class | Test | Red on HEAD |
|---|---|---|
| 42, 37 (refused group) | `worker::reoffer::class42_a_definition_refused_with_its_group_is_offered_again_and_a_delivered_one_is_not` | page 8 defined 0 times |
| 42 (spool eviction) | `worker::reoffer::class42_a_definition_evicted_from_the_spool_is_offered_again` | `[]` vs `[7]` |
| 42 (another run's group) | `worker::reoffer::a_lost_definition_of_another_session_is_counted` | 0 vs 3 counted |
| 42 (RUM view, D327) | `worker::reoffer::class42_a_view_refused_with_its_group_is_snapshotted_again_for_the_next_action` | action arrived without its view |
| 902 ordering | `worker::reoffer::incidents_are_admitted_after_the_window_profiles_of_their_wake` | incident spooled, profile refused |
| 43 (900) | `spool::tests::class43_a_stale_worker_cannot_reopen_todays_budget` | yesterday's charge reset the ledger |
| 903 (2) | `incidents::tests::an_incident_keeps_every_history_frame_its_blob_has_room_for` | 4 vs 8 frames |
| 11 (903 (3)) | `encode::tests::field_delta_referee_rejects_a_padded_varint_class_11` | referee accepted `80 00` |
| 903 (4), coverage | `encode::tests::field_delta_wraps_u64_fields_carries_256_entries_and_present_members` | green on HEAD (coverage only) |

Classes skipped, one line each:
- 4: `holders` is a `HashMap` that is never iterated. The order of re-offered definitions comes from the order of
  the lost lines and the `again` vector.
- 3: a loss during the close wait is covered by counting pending names again after the wait.
- 25: the parallel flake found here is a spool lock fault in production code, filed as **#1078**, not a budget.
- 26: no UI-time judgement is touched.

### Referee and broken variant

- **Generator:** the conserve generator (`worker::conserve::run`) now names pages as the session goes. Frames refer
  to any page named so far, and windows go through the worker's real admission path (`send`, D326 tiers, the
  ledger) instead of `spool_logs`.
- **Referee:** `names_referee`/`unresolved_pages` reads only the logs that reached the intake. The independent
  Python v3 decoder takes the frames' page ids from the arrived blobs, in one process for all seeds. For each seed,
  the referee checks that every page an arrived frame refers to is defined by an arrived log of its session. Any
  page that is not must be covered by that seed's arrived `dropped.pending_names`.
- **Broken variant:** `window::broken::forget_lost_definitions`, test-only. It forgets a definition whose last
  carrier was lost and counts nothing, which is how HEAD behaved. It is caught by:
  - `conserve::the_referee_catches_a_sender_that_forgets_lost_definitions` (caught on seed 6 of 24);
  - `reoffer::class11_an_evicted_definition_forgotten_is_caught` (deterministic).

### Results

- **gui-telemetry lib, touched modules** (`window:: rum:: spool:: incidents:: encode:: worker::`): 71/71 plain and
  71/71 with `GUI_COLD_CHECK=1`, with `--test-threads=1`.
  - In the default parallel runner, some tests in these modules flake on about 1 run in 4. That includes tests this
    task did not touch: `the_daily_cap_holds_and_resets_the_next_day`, `field_send_c_*` and
    `interrupted_close_conserves_every_carried_count`.
  - The root cause is **#1078**. A process spawned on another thread holds the spool's `flock` locks for a moment,
    so `take_day` denies admission or a claim is skipped.
  - PoC run, then removed: one thread spawning `/usr/bin/true` in a loop, while a lone `lock_file` loop on a
    private `volume.lock` was denied 38 times in 20,000.
  - This is a production data-loss path, filed owner POST-RELEASE.
- **Integration tests:**
  - `tests/delivery.rs` `names` tests: 2/2 plain and cold.
  - `tests/send.rs` `every_observed_page_visit_gets_a_view_or_a_drop_count` and
    `field_send_b_revisit_and_exact_input_membership`: 2/2 plain and cold. The first flaked once in parallel
    (1998 views), attributed to #1078; it passed 5/5 alone and 4/5 paired.
- **`field_referee.py --self-test`:** passes.
- **Measure gates** (`measure::`, release): 6/6 plain and cold. Every case sends all 7,200 frames, and the run-twice
  bytes are identical.
  - The scripted-minute bytes change on purpose. With the offered position advanced at close, compared with this
    same tree without it:

    | Case | Without | With | Change |
    |---|---|---|---|
    | Idle | 89,948 | 88,278 | −1,670 |
    | Scrolling | 387,651 | 383,556 | −4,095 |
    | App Data | 471,356 | 466,066 | −5,290 |

  - Why: the harness never admits, so before this change each of its six windows repeated every name not yet
    admitted. In production, admission follows each close, so the bytes there are unchanged in the common path.
  - The recorded D388 baseline (Idle 89,174) predates 6c8a708a's v4 site rows. The `measures.tsv` row is the
    perf-DX lead's to refresh.
- **field_alloc 0 (D300):** `crates/gui/tests/field_obs_measure.rs` is on the UI side in gui. No gui code changed;
  the new work is on the worker thread only.
- **`tools/check.sh <claimed paths>`:** PASS.

### Issues filed

- **#1078** (systemic, POST-RELEASE): a spawned child process holds the spool's flock locks for a moment, so
  admissions are denied and counted as dropped, and the crate's tests flake.
- **#1079** (minor, POST-RELEASE): `tools/field_profile.py` accepts padded varints.

### Merge paths

- `crates/gui-telemetry/src/encode.rs`
- `crates/gui-telemetry/src/incidents.rs`
- `crates/gui-telemetry/src/measure.rs`
- `crates/gui-telemetry/src/rum.rs`
- `crates/gui-telemetry/src/spool.rs`
- `crates/gui-telemetry/src/testkit.rs`
- `crates/gui-telemetry/src/window.rs`
- `crates/gui-telemetry/src/worker.rs`
- `crates/gui-telemetry/src/worker/conserve.rs`
- `crates/gui-telemetry/src/worker/reoffer.rs`
- `crates/gui-telemetry/tests/support/field_referee.py`
- `docs/research-2026-12-12-telemetry-data-loss.md`
- `docs/m10/telemetry-data-loss-handoff.md`

contract-tests: gui-telemetry lib worker::reoffer::{class42_a_definition_refused_with_its_group_is_offered_again_and_a_delivered_one_is_not, class42_a_definition_evicted_from_the_spool_is_offered_again, class11_an_evicted_definition_forgotten_is_caught, a_lost_definition_of_another_session_is_counted, class42_a_view_refused_with_its_group_is_snapshotted_again_for_the_next_action, incidents_are_admitted_after_the_window_profiles_of_their_wake}, worker::conserve::{every_frame_and_drop_count_arrives_exactly_once, the_referee_catches_a_sender_that_forgets_lost_definitions}, spool::tests::class43_a_stale_worker_cannot_reopen_todays_budget, incidents::tests::an_incident_keeps_every_history_frame_its_blob_has_room_for, encode::tests::{field_delta_referee_rejects_a_padded_varint_class_11, field_delta_wraps_u64_fields_carries_256_entries_and_present_members} (window:: rum:: spool:: incidents:: encode:: worker:: 71/71 plain and cold, --test-threads=1; parallel flakes are #1078); measure:: 6/6 release plain and cold (scripted bytes lower on purpose: names no longer repeated per window); delivery names 2/2 and send view/membership 2/2 plain and cold (issues 900, 901, 902, 903; 1078, 1079 filed)

## Round 2 (engineer)

Each reviewer repro is a test in this task's own files. Each was red on the tree before its fix: run on the old
code, or on a temporary switch that restored the old behaviour, removed after.

### Fixes

| Finding | Root cause | Fix | Test (red before) |
|---|---|---|---|
| Claude I1 (900) | `take_day` kept any ledger day not behind today, so a forward clock jump dated it a year ahead | The ledger's day is kept only if it is today or tomorrow, else reset (`spool.rs take_day`). New failure class 48 | `spool::tests::class48_a_ledger_dated_past_tomorrow_resets` (1, 2 and 365 days ahead; red at 2) |
| #1078 | A `flock` lock belongs to the open file description, which a child spawned on another thread shares until it execs; closing without unlocking left it held | `spool::Lock` unlocks before close (claims, day ledger, carry). The day ledger waits out a holder's turn, up to 100 tries 1 ms apart, as Mesa's Fossilize DB does | `spool::tests::class25_a_spawning_thread_never_turns_admission_into_a_volume_drop` (4,512 of 20,000 denied before), `class25_a_spawning_thread_never_holds_a_released_claim` (813 of 5,000), `worker::reoffer::class25_a_worker_beside_a_spawning_thread_drops_no_log` (Codex's repro: 64 of 1,000 dropped as volume); `field_send_b_daily_cap_waits_out_a_holders_turn_and_no_longer` replaces `..._denies_contended_admission_without_waiting` (the FIELD-SEND-B rule "contention denies" is what #1078 overturns) |
| Codex 1 (901) | A split RUM group's kept rest held actions whose view was only in the refused head | `Worker::pair_views`: such an action goes with a fresh snapshot of its view before it (`Rum::snapshot_view`, charged to the day), or is held back and counted in `dropped.rum` when the view is not this run's or the cap refuses it. It is committed only when the rewrite is durable (`commit_paired`). The same applies to the `submit` cut of a RUM group's first line | `worker::reoffer::class42_a_split_rum_group_pairs_its_kept_actions_with_their_view`, `class42_a_split_rum_group_of_another_run_holds_back_its_orphaned_actions` |
| Codex 2 (901) | The retire commit counted the window's lines but not its definitions; their fate lived only in memory | `Spool::retire_window(.., owner)` counts another session's definitions as `pending_names` in the same carry commit, on both paths (refusal, and eviction through `put_while_sending(.., owner, ..)`). `Worker::reoffer_retired` then takes only this session's own | `worker::reoffer::class42_a_refused_definition_of_another_run_is_counted_before_a_crash` (Codex's repro: the carry held only `rejected 1`), `a_lost_definition_of_another_session_is_counted` (now asserts the carry) |
| Codex 3 (901) | `repair_oversized` kept a line `hard_stop` had cut the names table off, so its definitions were not accounted | Definitions a cut takes off a surviving line go to `lose_definitions` like a lost line's | `worker::reoffer::class42_definitions_a_repair_cuts_off_a_line_are_counted` (6,000 pages; 0 counted before) |
| Codex 4, Claude P2 | Losses were counted before the rewrite that made them durable, and the original replayed after a refused rewrite | A loss counts only after the spool change is durable. `repair_oversized` returns false and skips the group on a refused rewrite. A refused head whose rest the disk refuses leaves the group whole, and it is counted when it is tried again | `a_repair_the_disk_refuses_counts_nothing_until_it_is_written`, `a_refused_head_whose_rest_the_disk_refuses_is_counted_once` (1,001 counted before; a read-only spool folder makes the disk refuse) |
| Codex 5 (902) | Each `Message::Directory` replaced `Incidents` and its `queued` set while the first copy waited in `incident_logs` | Attaching the same folder again keeps the existing set. A new folder first spools what the old one staged (`Incidents::directory`) | `worker::reoffer::an_incident_attached_twice_in_one_wake_is_spooled_once` (2 before) |
| N1 | `commit_views` added one per view per group; `lost` took off one per line | `Rum::lost(&[Value])` takes off one per distinct view per group | `rum::tests::a_lost_group_takes_off_what_its_admission_counted` |
| N3 | Stale numbers | `measure.rs` doc records 88,278 / 383,556 / 466,066 since this task | - |

### The guarantee for item 5

I chose to state the guarantee exactly rather than make a second send impossible:

- **Counts are never taken twice.** A loss is counted, and what it carried handed back, only after the spool change
  that makes it a loss is durable.
- **Delivery is at least once on a refused disk write only.** When the disk refuses the rewrite of a split group's
  remainder after the head was delivered, the worker sends the rest from its in-memory copy. A retry or exit then
  replays the original, delivered head included. The investigator drops the copy by its event key
  (`tools/field_profile.py` `Store.fresh`, lines 937-950). A name definition is a map entry by id, so a second one
  changes nothing.

Why not "never": making a second send impossible needs a durable record of how far the intake took the group. On a
disk that refuses writes, that record cannot be written either. Unlinking the original and keeping the rest only in
memory would instead lose the rest uncounted at exit (#1082).

### Bounded and filed

- **P1 (two live workers):**
  - When another live worker evicts our group, its retire commit now counts our definitions as `pending_names`.
  - They are counted but not offered again, and a crash before our next window loses our own re-offers. Filed #1081.
- **Residual orphan:**
  - An action delivered in another group after every snapshot of its view was lost, once the session can no longer
    take a new one, still arrives orphaned. Only the lost view line is counted.
  - Closing it needs a D327 change (a snapshot per group, which is the architect's call) or a spool scan. Filed #1080.
- **Memory fallback:** a group held only in memory at exit is dropped uncounted. Filed #1082.
- **Test timing:** `field_send_c_generated_retries` failed once in about 10 parallel runs and has not failed since
  (16/16). The cause is not proved: 5 MB debug posts under `SEND_TIMEOUT`. Filed #1083.

### Generator and referee

- **Generator (N2):** `conserve::run` turns RUM on for odd seeds. It visits a page per window and makes up to 3
  actions on it. RUM posts get their own scripted answers (202, 400, 413, 500 and 304), and RUM groups are refused,
  evicted, split and replayed like any group.
- **Referee:** `names_referee` reads only the logs that reached the intake. On top of round 1's unresolved-page bound
  it checks two things:
  - No `(session, table, id)` definition arrives twice (`defined_twice`). This is strict, because the generator
    injects no disk-write failures.
  - No arrived RUM action lacks an arrived view (`orphan_actions`). This is strict on seeds with the whole day's cap.
    Elsewhere it is bounded by the seed's `dropped.rum`, because the cap may refuse a fresh snapshot.
- **Broken variants** (all `#[cfg(test)]` and thread-local), each caught:
  - `window::broken::offer_admitted_definitions` by `the_referee_catches_a_sender_that_offers_a_delivered_definition_again`;
  - `rum::broken::drop_views` by `the_referee_catches_a_sender_that_leaves_an_action_without_its_view`;
  - `rum::broken::forget_lost_views` by `worker::reoffer::class11_the_split_case_catches_a_sender_that_forgets_lost_views`.
    In the generator, a forgotten view heals when the view ends, because ending it takes a snapshot anyway.
  - Round 1's `forget_lost_definitions` is still caught.
- **Test hook:** the `waiting` kill point of `interrupted_close_conserves_every_carried_count` now fires when the
  worker enters the wait with posts outstanding, before the clock check. On a loaded machine the 5 ms stop budget
  could be spent on staging, so the old timeout-only point was never reached. The code path is otherwise the same: a
  timeout there could only come at the deadline.

### Class to test (round 2)

- **48** (new): `class48_a_ledger_dated_past_tomorrow_resets`.
- **25:** the three `class25_*` tests and `field_send_b_daily_cap_waits_out_a_holders_turn_and_no_longer`.
- **42 and 37:** `class42_a_split_rum_group_*`, `class42_a_refused_definition_of_another_run_is_counted_before_a_crash`,
  `class42_definitions_a_repair_cuts_off_a_line_are_counted`, the two disk-refusal tests, and the N1 rum test.
- **11:** the three new broken variants above.
- Classes skipped: as in round 1. No new state transition touches the others.

### Results

- **gui-telemetry lib, touched modules** (`spool:: worker:: window:: rum:: incidents:: encode::`): 86/86 in the
  default parallel runner.
  - 8 runs plain and 8 with `GUI_COLD_CHECK=1` after the last edit, all green, with load about 11 on 10 cores.
  - Earlier in the round there was one `field_send_c_generated_retries` failure (#1083) and two hits of the
    `waiting` kill-point race, which is fixed above.
- **`measure::`, release:** 6/6 plain and cold. The scripted bytes are unchanged from round 1 (88,278 / 383,556 /
  466,066), and every case sends all 7,200 frames.
- **Integration:** `delivery` names 2/2 and `send` `every_observed_page_visit_gets_a_view_or_a_drop_count` plus
  `field_send_b_revisit_and_exact_input_membership` 2/2, plain and cold.
- **`field_referee.py --self-test`:** passes.
- **`tools/check.sh <claimed paths>`:** PASS.

### Merge paths (round 2)

- `crates/gui-telemetry/src/encode.rs`
- `crates/gui-telemetry/src/incidents.rs`
- `crates/gui-telemetry/src/measure.rs`
- `crates/gui-telemetry/src/rum.rs`
- `crates/gui-telemetry/src/spool.rs`
- `crates/gui-telemetry/src/testkit.rs`
- `crates/gui-telemetry/src/window.rs`
- `crates/gui-telemetry/src/worker.rs`
- `crates/gui-telemetry/src/worker/conserve.rs`
- `crates/gui-telemetry/src/worker/reoffer.rs`
- `crates/gui-telemetry/tests/support/field_referee.py`
- `docs/failure-classes.md`
- `docs/research-2026-12-12-telemetry-data-loss.md`
- `docs/m10/telemetry-data-loss-handoff.md`

contract-tests: gui-telemetry lib worker::reoffer::{class42_a_definition_refused_with_its_group_is_offered_again_and_a_delivered_one_is_not, class42_a_definition_evicted_from_the_spool_is_offered_again, class11_an_evicted_definition_forgotten_is_caught, a_lost_definition_of_another_session_is_counted, class42_a_refused_definition_of_another_run_is_counted_before_a_crash, class42_definitions_a_repair_cuts_off_a_line_are_counted, a_repair_the_disk_refuses_counts_nothing_until_it_is_written, a_refused_head_whose_rest_the_disk_refuses_is_counted_once, class42_a_split_rum_group_pairs_its_kept_actions_with_their_view, class11_the_split_case_catches_a_sender_that_forgets_lost_views, class42_a_split_rum_group_of_another_run_holds_back_its_orphaned_actions, class42_a_view_refused_with_its_group_is_snapshotted_again_for_the_next_action, incidents_are_admitted_after_the_window_profiles_of_their_wake, an_incident_attached_twice_in_one_wake_is_spooled_once, class25_a_worker_beside_a_spawning_thread_drops_no_log}, worker::conserve::{every_frame_and_drop_count_arrives_exactly_once, the_referee_catches_a_sender_that_forgets_lost_definitions, the_referee_catches_a_sender_that_offers_a_delivered_definition_again, the_referee_catches_a_sender_that_leaves_an_action_without_its_view, interrupted_close_conserves_every_carried_count}, spool::tests::{class43_a_stale_worker_cannot_reopen_todays_budget, class48_a_ledger_dated_past_tomorrow_resets, class25_a_spawning_thread_never_turns_admission_into_a_volume_drop, class25_a_spawning_thread_never_holds_a_released_claim, field_send_b_daily_cap_waits_out_a_holders_turn_and_no_longer}, rum::tests::a_lost_group_takes_off_what_its_admission_counted, incidents::tests::an_incident_keeps_every_history_frame_its_blob_has_room_for, encode::tests::{field_delta_referee_rejects_a_padded_varint_class_11, field_delta_wraps_u64_fields_carries_256_entries_and_present_members} (spool:: worker:: window:: rum:: incidents:: encode:: 86/86 in the default parallel runner, 8 runs plain and 8 cold); measure:: 6/6 release plain and cold; delivery names 2/2 and send view/membership 2/2 plain and cold (issues 900, 901, 902, 903, 1078; 1080, 1081, 1082, 1083 filed)

## Round 3 (engineer)

### Codex r2, item 4: a loss counted while its group is still on disk

- **Root cause:** `Spool::remove` ignored the result of `remove_file`, and `Spool::rewrite` of an empty remainder
  reported success whatever the removal did. So `apply_group` counted a refused one-frame rest while the original
  still held it. After a restart the original replayed, and the frame was counted again: the carry held two
  `rejected 1` and two `lost_frames 1`.
- **Fix:**
  - `Spool::remove` returns whether the group is gone. That is true for a memory group, a removed file or a file
    already gone, and false when the disk refuses.
  - An empty `rewrite` returns that result, so every caller that counts after a rewrite now counts only once the
    group is really gone. Those callers are `apply_group`, the `submit` cut and `repair_oversized`.
- **Every other caller checked:**
  - `make_room`'s eviction had the same pattern: it handed a group back as dropped before removing it. It now
    counts the group only once it is removed, and a group the disk keeps frees no room.
  - Retirement already counted only after its rename succeeded.
  - The other `remove` callers count nothing: the `submit` empty group, and the test setups.
- **Delivery:** a replayed head that was already delivered stays at-least-once on a disk failure (D322). The
  investigator drops the copy by its event key.

### Tests (red before the fix)

- `worker::reoffer::a_refused_rest_the_disk_cannot_remove_is_counted_once_across_a_restart` is Codex's case:
  - A 1,001-log window group sits in a read-only spool folder, so the disk will neither rewrite nor remove it.
  - The intake takes the first 1,000 logs and refuses the one-frame rest. Then the worker restarts.
  - The test asserts exactly one `rejected` and one `lost_frames` in all, and that the refused rest never arrives.
  - Red with the old empty-rewrite result: `rejected` was 1 before the restart, while the original held it.
- `spool::tests::a_group_the_disk_will_not_remove_is_not_handed_back_as_dropped` covers the eviction path. It was
  red with the old order: the group was handed back while still on disk.

### Results

- **Touched modules** (`spool:: worker:: window:: rum:: incidents:: encode::`): 88/88 in the default parallel
  runner, 4 runs plain and 4 with `GUI_COLD_CHECK=1` after the last edit.
- **`tools/check.sh <claimed paths>`:** PASS.
- **`measure::`:** not rerun. The change touches only the spool's removal and eviction, which the scripted minute
  does not reach.

### Merge paths

Unchanged from round 2:

- `crates/gui-telemetry/src/encode.rs`
- `crates/gui-telemetry/src/incidents.rs`
- `crates/gui-telemetry/src/measure.rs`
- `crates/gui-telemetry/src/rum.rs`
- `crates/gui-telemetry/src/spool.rs`
- `crates/gui-telemetry/src/testkit.rs`
- `crates/gui-telemetry/src/window.rs`
- `crates/gui-telemetry/src/worker.rs`
- `crates/gui-telemetry/src/worker/conserve.rs`
- `crates/gui-telemetry/src/worker/reoffer.rs`
- `crates/gui-telemetry/tests/support/field_referee.py`
- `docs/failure-classes.md`
- `docs/research-2026-12-12-telemetry-data-loss.md`
- `docs/m10/telemetry-data-loss-handoff.md`

contract-tests: gui-telemetry lib worker::reoffer::{class42_a_definition_refused_with_its_group_is_offered_again_and_a_delivered_one_is_not, class42_a_definition_evicted_from_the_spool_is_offered_again, class11_an_evicted_definition_forgotten_is_caught, a_lost_definition_of_another_session_is_counted, class42_a_refused_definition_of_another_run_is_counted_before_a_crash, class42_definitions_a_repair_cuts_off_a_line_are_counted, a_repair_the_disk_refuses_counts_nothing_until_it_is_written, a_refused_head_whose_rest_the_disk_refuses_is_counted_once, a_refused_rest_the_disk_cannot_remove_is_counted_once_across_a_restart, class42_a_split_rum_group_pairs_its_kept_actions_with_their_view, class11_the_split_case_catches_a_sender_that_forgets_lost_views, class42_a_split_rum_group_of_another_run_holds_back_its_orphaned_actions, class42_a_view_refused_with_its_group_is_snapshotted_again_for_the_next_action, incidents_are_admitted_after_the_window_profiles_of_their_wake, an_incident_attached_twice_in_one_wake_is_spooled_once, class25_a_worker_beside_a_spawning_thread_drops_no_log}, worker::conserve::{every_frame_and_drop_count_arrives_exactly_once, the_referee_catches_a_sender_that_forgets_lost_definitions, the_referee_catches_a_sender_that_offers_a_delivered_definition_again, the_referee_catches_a_sender_that_leaves_an_action_without_its_view, interrupted_close_conserves_every_carried_count}, spool::tests::{class43_a_stale_worker_cannot_reopen_todays_budget, class48_a_ledger_dated_past_tomorrow_resets, class25_a_spawning_thread_never_turns_admission_into_a_volume_drop, class25_a_spawning_thread_never_holds_a_released_claim, field_send_b_daily_cap_waits_out_a_holders_turn_and_no_longer, a_group_the_disk_will_not_remove_is_not_handed_back_as_dropped}, rum::tests::a_lost_group_takes_off_what_its_admission_counted, incidents::tests::an_incident_keeps_every_history_frame_its_blob_has_room_for, encode::tests::{field_delta_referee_rejects_a_padded_varint_class_11, field_delta_wraps_u64_fields_carries_256_entries_and_present_members} (spool:: worker:: window:: rum:: incidents:: encode:: 88/88 in the default parallel runner, plain and cold); measure:: 6/6 release plain and cold (round 2); delivery names 2/2 and send view/membership 2/2 plain and cold (round 2) (issues 900, 901, 902, 903, 1078; 1080, 1081, 1082, 1083 filed)
