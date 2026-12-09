# FIELD-SEND-B brief (telemetry, cap 3)

Canonical sources:
- ADR-0051 §5 (perf incidents), §7 "RUM" table (around line 372), §7 volume and order, §4.3, D316 (frames blob v2),
  §10 rows "no scroll in RUM" and "one RUM view per run", §14 row 9.
- Decisions: D298 (track, log, measure only), D310 (volume), D311/D313 (Feed waker, timed wait), D316.

## Goal

From one session's logs and RUM an investigator can follow:
- each page visit;
- each user action, with keys that join it to the exact frame and present that showed it;
- each scroll gesture as one action;
- each perf incident with its offending frames.

## Items

1. Add RUM views, one per page visit (§7 RUM table): `view.name` is the page, `view.url` is `app://<service>/<page>`.
   The page comes from each record's `page` id and the names delta's `pages`. Today there is one view per run.
2. Add RUM actions with join keys: `click`, `scroll`, or `custom`.
   - `action.target.name` is the component path.
   - `context` is `{frame, input_seq, mono_ns, shown_ns, latency_ms, components, input_kind}`.
   - RUM `session.id` equals the logs' `session_id`.
3. Send one scroll action per gesture, from `gui::observe::ScrollGesture` (FIELD-PRESENT), with `frames`, `missed`
   and `distance_px`. `input_seq` is the gesture's first input and `latency_ms` its p95. Drop the old 500 ms
   observer rate limit.
4. Perf incidents (§5).
   - A record with a `detectors` bit (FrameRecord offset 256) produces one `incident` log, `incident.kind: "perf"`,
     at most one per signature per session minute, with the §5 fields.
   - Its `blob` holds the offending frames plus the 2 before: at most 8 frames, ≤ 32 KB.
   - The same incident goes to RUM as an `error` with context `{frame, detector, signature}`.
   - FIELD-DETECT is filling the bit in parallel right now. Test with records whose bit is set by hand. Do not wait
     for it, and do not edit crates/gui.
5. Issue 871: frames blob v2. Assemble it on the worker from each OS window's `Feed::presents` header and its exact
   `(input_seq, arrival_ns)` list. The wire format is in the issue text and D316. Surface whole-present losses
   (`presents_dropped`, `gpu_times_lost`).
6. Issue 862 (systemic): two live workers on one telemetry folder send each other's spooled groups.
   - Make each spool file sent exactly once between live processes, with a per-file claim such as an atomic rename
     to a sending name.
   - A claim left by a dead process must be recovered.
   - Repro: tests/delivery.rs `live_workers_share_one_daily_cap`.
7. Issue 864: the last window's name drain at stop exceeds its share. Bound it, or record in the README why the
   excess is bounded.

## Paths

crates/gui-telemetry/src/ (rum.rs, incidents.rs, worker.rs, worker/, encode.rs, spool.rs, window.rs, volume.rs,
lib.rs), crates/gui-telemetry/tests/, crates/gui-telemetry/README.md, tools/fixtures/field/ (only new fixture keys).

## Not yours

- crates/gui: FIELD-DETECT works there.
- crates/shadcn/src/run.rs and crates/gui/src/mailbox.rs carry another agent's uncommitted diff. Don't touch them.
  If you need a change in either, report it.

## Rules

- Write a red-first test for each item. Prove each one with a targeted revert of your own lines.
- Filter every test run to your own tests; no full suites. Cargo with `SHADCN_RS_AGENT=FIELD-SEND-B`.
- Edit with Edit/Write only. Never print or commit a token or `.env`.
- No live Datadog sends: tests use the intake stub in testkit.rs.
- Finish with `tools/check.sh <your paths>`.

Report at the end of this file, per item:
- what changed;
- the test name, and whether it fails without the fix;
- the files touched;
- the commands you ran;
- anything left.

## Engineer report

| Item | Implementation and evidence |
|---|---|
| 1. Page visits | `rum.rs`, `window.rs`, `worker.rs`. Frame page IDs resolve through the feed's name deltas. The sender gives each visit its own view ID and preserves previous views for late actions. `field_send_b_revisit_and_exact_input_membership` saw Home → Settings → Home. Restricting the sender to one view reproduced (1 Home, 0 Settings) instead of (2 Home, 1 Settings). |
| 2. Action joins | `rum.rs`, `window.rs`, `worker.rs`, `lib.rs`. The action carries the input sequence, its arrival and shown times, and the OS window and present IDs. UI frames and compositor-only presents remain distinguishable. The revisit test used an independent wire reader to match the RUM data to the logged present membership and the finished UI frame. Removing the RUM present key reproduced a null join. `recorded_input_sends_clicks_and_typing_but_no_password` checks the named target, session ID, page URL and masked input. |
| 3. Gestures | `rum.rs`. Completed render-thread gestures provide first-input identity, frame and missed counts, distance and p95. `field_send_b_scrolls_are_one_action_per_gesture` sent two groups of wheel events and compared the two actions with the observer deliveries. Skipping completed gestures reproduced zero actions. The producer currently supplies no scroller path for a completed gesture, tracked in issue 883. |
| 4. Perf incidents | `incidents.rs`, `window.rs`, `worker.rs`, `rum.rs`. Finished detector records generate signature-deduplicated logs and RUM errors. The log stores resolved attribution and a bounded frame history. D319 flag 64 generates a scroll latency incident tied to its ending present and first input. `field_send_b_perf_incidents_are_deduplicated_per_minute` reproduced zero incidents before the implementation and passed afterward. `field_send_b_scroll_incident_points_to_present` fails when flag 64 recognition is reverted. |
| 5. Frames v2 and D318/D319 | `encode.rs`, `worker/join.rs`, `window.rs`, `worker.rs`. The blob has an OS-window header and complete 12-byte membership entries. Window logs surface feed and transport losses. The worker calls `Joiner::shown` before `join`, retains early presents for UI blocks published in a later drain, and calls `unshown` at the frame/time bound or shutdown. Omitting wire membership broke the revisit test. Reverting the age bound broke `field_send_b_holds_unjoined_frames_only_to_the_bounds`. Clearing the retained presents broke `field_send_b_joins_a_present_drained_before_its_ui_record`. FIELD-TOOL's decoder is tracked in issue 872. |
| 6. Spool claims | `spool.rs`, `worker.rs`. Per-group OS file locks cover reading, sending, partial rewrites, and eviction. The live-worker test reproduced the same session log twice before the fix, then passed. `field_send_b_claim_is_recovered_after_process_exit` proves a killed claim holder releases the group. The existing daily-cap repro passed. |
| 7. Last-window names | `README.md`. The bound accounts for JSON escaping, envelopes and names carried from earlier windows. `field_send_b_shutdown_names_have_a_finite_escaped_bound` checks 600 escaped names, including the expected over-share shutdown drain. This item documents the existing policy, so the bound test has no intentional red variant. |

The operating limits and new fields are in the telemetry README and the fixture README. Coverage is in
`tests/send.rs`, `tests/delivery.rs`, `src/window.rs`, `src/spool.rs` and `src/worker/join.rs`.

Commands used on macOS, with `SHADCN_RS_AGENT=FIELD-SEND-B` for every Cargo invocation:

- `cargo test -q -p gui-telemetry --lib field_send_b`
- `cargo test -q -p gui-telemetry --test delivery field_send_b`
- `cargo test -q -p gui-telemetry --test delivery live_workers_share_one_daily_cap`
- `cargo test -q -p gui-telemetry --test send field_send_b` (also with `GUI_COLD_CHECK=1`)
- `cargo test -q -p gui-telemetry --test send recorded_input_sends_clicks_and_typing_but_no_password`
- `cargo clippy -q -p gui-telemetry --all-targets --locked --no-deps -- -D warnings`
- `tools/check.sh crates/gui-telemetry/src crates/gui-telemetry/tests crates/gui-telemetry/README.md tools/fixtures/field/README.md docs/m10/handoff-field-send-b.md`

FIELD-DETECT supplied `Shows::new` for issue 882. The worker now reconstructs its borrowed join view from retained
present data. The issue 882 regression drains the present with no UI record queued, then publishes the UI block
on the next drain. With retention disabled, that drain returned zero finished records and left the block waiting
for expiry. With retention enabled, it returned one joined record with 290 ns shown time and 100 ns render time.
FIELD-DETECT also corrected the shared `gui/src/app.rs` window-area lint that interrupted the first
scoped check (issue 881). The final scoped check passed workspace type checking, formatting, telemetry Clippy
and scoreboard ratchets. The filtered tests and cold scenarios passed. All intake tests used localhost.

## Round 2

| Review item | Change | Regression and targeted revert |
|---|---|---|
| RUM queue overrun | Added `dropped.rum` to window logs and the existing counter carry path. Materialize RUM before spooling the next window, then attempt delivery. Actions, errors and long tasks outrank view snapshots. Both READMEs document the drop counter. | `every_observed_page_visit_gets_a_view_or_a_drop_count` received 2,000 views for 2,001 visits and failed with zero reported drops before the fix and with the counter transfer disabled. Reversing queue priority broke `field_send_b_view_snapshots_yield_to_actions_and_errors`. |
| D310 daily cap | Serialize ledger admission with a stable OS sidecar lock and atomic replacement. Lock contention and ledger I/O errors deny admission and count as volume loss. | `field_send_b_concurrent_starts_cannot_overspend_the_daily_cap` admitted 5,782 bytes against 900 before the fix and 4,543 with the old admission restored. Removing the lock also broke `field_send_b_daily_cap_denies_contended_admission_without_waiting`. |
| Early present expiry | Wake at the earliest pending UI-block or retained-present deadline. | `a_present_without_a_ui_block_arms_expiry` saw no deadline before the fix or when the present deadline was removed. |
| Revisit action identity | Assert that both clicks point to their originating visit ID. | `field_send_b_revisit_and_exact_input_membership` failed when actions were assigned to the latest visit. |
| Visit history | Keep 4,096 visits for late attribution. Snapshot evicted visits if dirty and count actions that arrive after their visit is pruned. | `field_send_b_visit_history_is_bounded` retained 4,097 before pruning and when eviction was disabled at the boundary. |
| Inputs before a view | Hold inputs for the first real view. Queue early errors for the same view and account for unfinished events at shutdown. | `field_send_b_view_lookup_before_frames_creates_no_visit` found a synthetic view before the fix and when fallback creation was restored. |
| Scroll incident page | Resolve the page by the last joined UI frame shown at or before the gesture's present. | `field_send_b_scroll_incident_points_to_present` selects the earlier shown page, even when a later page is already in the timeline. It failed with the original zero-commit lookup and with the unresolved page restored. |
| D320 handled inputs and closing gestures | Copy the exact input identities and truncation flag into each queued UI block and pass them to the GUI joiner. Drain standalone gestures after presents and again at shutdown. A slow standalone gesture produces a log and RUM error keyed by window and first input. | `field_send_b_close_gesture_incident_has_no_present_sequence` checks the GUI threshold and incident payload, including the absence of a present identity or synthetic present. It failed when standalone emission was absent and when the emission was disabled again. |

The filtered telemetry tests and delivery repros passed both normally and with `GUI_COLD_CHECK=1`. The scoped
`tools/check.sh` command above passed. All checks used `SHADCN_RS_AGENT=FIELD-SEND-B` and localhost intake stubs.
