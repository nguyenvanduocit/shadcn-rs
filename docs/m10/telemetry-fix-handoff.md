# TELEMETRY-FIX round 1

## #1079 — canonical ULEB128

The investigator accepted an empty frames blob with its frame count padded to `80 00`. The new test failed with “FormatError not raised” plain and cold. The decoder now rejects a multibyte varint whose last byte is zero. The test also covers a padded nonzero value, a padded ten-byte value, canonical zero, 128, and the largest u64.

## #1082 — exit accounting

Replacing the active spool directory with a regular file made group writes fail without relying on permissions. Before the fix, the next window lacked `dropped.spool` in both modes. After the worker's final answer wait, it now drains the remaining memory groups through the existing spool-loss and definition accounting. The restart test recovers two lost logs, eight lost frames and four message drops carried by the lost window. A durable group survives for replay, and a memory group acknowledged before shutdown contributes zero losses.

If the carry ledger also refuses writes, the worker retains the first failed carry through the answer wait and reports the combined unsaved counts on stderr. A child-process test observes the exit summary with the disk still refusing writes. Each expected count appears once.

## #1083 and #1036 — retry and acknowledgement

ADR-0051 §7 specifies at-least-once delivery. A missing HTTP answer becomes `Outcome::Retry`. The worker releases its flight and parks the groups in the spool until another send wake. The old tests interpreted an empty flight after one wake as a completed delivery, then compared raw receiver entries directly with logical IDs.

The test intake now commits a chosen batch and closes the connection before replying. With the original drain and assertions, the generated test received only IDs 0 and 1 of 18 for seed 1. The isolation test received only ID 0. Driving the next wake while retaining the old assertions gave `0, 1, 0, 1, 2, …, 17` and `0, 0, 2`. Both failure stages reproduced plain and cold without sleeps. These runs establish the failure path. The historical runs had no timing trace to identify which individual HTTP operation expired. Compression occurs before the HTTP call, while the shutdown deadline can elapse during compression.

The tests drive wakes until the spool is empty, require a physical replay, compare repeated payloads, and check logical IDs in first-delivery order. The generated case verifies the original byte and count bounds across all three seeds. A testkit channel releases the first transient refusal before shutdown for seed 1 and holds it past the stop deadline for seeds 17 and 71. The isolation case refuses ID 1 on every attempt and requires exactly one counted rejection. Both tests exercise the production five-second HTTP timeout configuration.

## Verification

The five filtered tests passed plain and with `GUI_COLD_CHECK=1`. The scoped `SHADCN_RS_AGENT=TELEMETRY-FIX tools/check.sh` on the seven merge paths exited zero with `check: PASS`, including all-target Clippy with warnings denied. Independent review subsequently reproduced three failures, addressed in r2.

```sh
python3 -B -m unittest discover -s tools/fixtures/field -p test_varint.py -k test_frame_count_requires_canonical_uleb128
SHADCN_RS_AGENT=TELEMETRY-FIX cargo test -p gui-telemetry --lib -- memory_only_window_is_counted_at_exit memory_losses_are_reported_when_even_the_exit_carry_is_refused field_send_c_generated_retries field_send_c_rejected_group_isolated
```

## Merge paths

- `tools/field_profile.py`
- `tools/fixtures/field/test_varint.py`
- `crates/gui-telemetry/src/spool.rs`
- `crates/gui-telemetry/src/worker.rs`
- `crates/gui-telemetry/src/worker/conserve.rs`
- `crates/gui-telemetry/src/testkit.rs`
- `docs/m10/telemetry-fix-handoff.md`

## r2

All three permanent review repros failed on r1 in both modes. A loopback intake received a session and held its HTTP 202 through shutdown, yet stderr reported `spool 1`. The seed 17 fixture failed its pending-flight assertion when the client timeout preceded intake receipt. The physical replay check accepted `[0, 2, 2]` after the ACK for 0 was suppressed.

**Exit accounting (#1082).** The worker drains available answers, remembers the submitted prefix of a memory group after an unanswered POST, and carries its original log lines for re-offer. A later transient refusal still leaves the earlier delivery uncertain. Unsubmitted lines go through the existing loss accounting. If carry also refuses writes, stderr reports the number of uncertain logs separately. On restart the spool stages carried groups, commits their publication markers, then renames them into the send queue. Reopening after a partial publication completes the remaining renames and preserves the count ledger.

The held-202 test exercises both disk outcomes. With a refusing carry, it observes `uncertain 1` and zero spool losses. With a writable carry, it reads the original payload in the next worker's POST and checks the next window for zero spool losses. The split-group case recovers exactly 1,000 submitted logs and counts the two unsent logs. The interrupted-publication case preserves four carried message drops and avoids replaying a group already consumed.

**Retry ordering and identity (#1083, #1036).** The fixture controls the worker's production request and answer channels. Seed 17 delivers the client timeout before forwarding the held request, reproducing the five-second timeout and sixth-second receipt ordering without a wall-clock delay. Seed 1 puts a transient HTTP response before shutdown and seed 71 leaves a flight pending. The receiver records each committed POST and the complete batch whose ACK it suppresses. The referee requires one identical physical replay and checks first-delivery order. Its self-test rejects `[0, 2, 2]` and accepts `[0, 0, 2]`.

Nine filtered Rust tests and the Python varint test passed both plain and with `GUI_COLD_CHECK=1`. The final `SHADCN_RS_AGENT=TELEMETRY-FIX tools/check.sh` on the seven merge paths above exited zero with `check: PASS`, including all-target Clippy with warnings denied.

contract-tests: Varint.test_frame_count_requires_canonical_uleb128; spool::tests::restart_finishes_partial_reoffer_publication_once; worker::conserve::held_session_ack_at_exit_is_uncertain; worker::conserve::timed_out_prefix_is_reoffered_and_only_unsent_logs_count_as_lost; worker::conserve::memory_only_window_is_counted_at_exit; worker::conserve::memory_losses_are_reported_when_even_the_exit_carry_is_refused; worker::conserve::seed_17_timeout_precedes_relay_receipt; worker::conserve::replay_of_an_acknowledged_group_cannot_stand_in_for_the_lost_ack; worker::conserve::field_send_c_generated_retries; worker::conserve::field_send_c_rejected_group_isolated
