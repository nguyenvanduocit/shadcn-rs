# FIELD-SEND-C — brief (engine lane, cap 3)

Canonical decisions: **D310** (volume: 500 KB of logs per active minute, 125 MB per install per day; under
pressure, keep window profiles and detector/jank frames first and count what is dropped) and **D322** (an owner
thread holds the spool, windows and RUM; a send thread only POSTs; close never waits on the network more than
100 ms; delivery is at-least-once, and readers dedupe by (session, kind, window_index, digests)). Read ADR-0051
§7 and docs/m10/field-spike.md for the Datadog intake limits: 5 MB per request, 1,000 logs per request, about
1 MiB per log. The intake answers 202 for a log over about 1 MiB but silently drops its attributes.

## Issues (docs/issues.tsv; the id is the row number minus 1)

1. **819.** The worker batches by log count only (worker.rs `BATCH`). Batch by bytes too, so that no request
   exceeds 5 MB (uncompressed, as the intake measures it; confirm in field-spike.md) or 1,000 logs. Each log
   must be capped by the sender itself: a log over the per-log ceiling is never sent as is. Use the ADR-0051
   rule if one exists (split, or drop and count); otherwise ask me.
2. **887.** RUM lines enter the spool through `put`, not `spool_logs`, so they bypass the D310 daily cap.
   Count RUM bytes against the same daily ledger. When the cap is reached, the D310 priority order applies.
   RUM views and actions are part of what we keep; decide where they rank and ask me if ADR-0051 does not say.
3. **888.** Under D322 each spooled group is its own POST. Measure first: drain a full spool after an offline
   period (a test with the intake stub; count POSTs and wall time). Then batch consecutive groups into one POST,
   up to the byte and log limits, on the send thread.
   - Close must still never wait more than 100 ms (class 22).
   - At-least-once still holds.
   - A batch that fails must leave every group in it spooled.
   - A partial answer (some groups acknowledged) cannot happen with one POST, so a batch is one unit:
     acknowledged or not.

## Engine-lane steps

- Research: ADR-0051 §7 is the peer section. Add a short paragraph to the handoff if you consult a peer
  sender. Examples: the Datadog or OpenTelemetry exporters' batch-by-bytes logic, if they are in references/.
  Use `refx` first.
- Red tests first, each shown failing on the current tree:
  - a batch of near-ceiling logs stays at or under 5 MB and 1,000 logs per request;
  - an oversized log is never sent whole;
  - RUM bytes advance the daily ledger, and the cap then holds RUM back in the D310 order;
  - draining N spooled groups takes ceil(bytes / limit) POSTs, not N;
  - a failed batched POST leaves all of its groups spooled, and they are resent once on success;
  - close during a batched POST returns in at most 100 ms.
- The area's seeded generator: if gui-telemetry has a seeded spool or delivery generator (tests/delivery.rs?),
  extend it with random group sizes, failures and closes. Its referee checks that every group is delivered at
  least once, that none is lost, and that each request is within limits. Show that a deliberately broken variant
  (one that ignores the byte limit) is caught.
- No allocation added on the UI thread. Send-thread allocations are fine.

## Rules

- Claimed: crates/gui-telemetry/src, tests, README.md, examples. Ask me for anything else.
- Edit only with Edit/Write. Prefix every cargo command with `SHADCN_RS_AGENT=FIELD-SEND-C`. Run filtered tests
  only, never a full suite.
- No Datadog send. Use the loopback intake stub.
- Finish with `tools/check.sh <claimed paths>` exit 0, and do not commit.
- Append a "Round 1 report": per item, what changed, the test name, whether it fails without the fix
  (yes/no), and the files touched. Add the drain measurement before and after, the generator seeds with their
  result, and anything left open.

## Round 1 report

### 819 — intake limits

New logs already used the ADR-0051 hard stop. Replay now checks stored logs before making a request. An oversized event is cut and counted, and an oversized frames log is dropped whole. The owner budgets the actual uncompressed JSON, including array framing, and caps each request at 1,000 records. The transport constructs and compresses the request.

| Regression test | Fails without the fix? | Observed failure |
|---|---|---|
| `field_send_c_replay_hard_stop` | Yes | Bypassing the replay repair sent the oversized event without its cut. |
| `field_send_c_generated_retries` | Yes | Removing the byte check produced an oversized inflated request at seed 1. |

Files touched for intake limits include `src/worker.rs`, `src/worker/conserve.rs`, `src/testkit.rs` and the telemetry README. ADR-0051 §7 and the loopback test use the field spike's uncompressed intake limit. Rune's browser importer also closes a batch on either count or bytes at `references/opencode-rune/apps/desktop/src/surfaces/browser/cookie_import.rs:175`. Telemetry measures the actual serialized bytes.

### 887 — shared daily admission

ADR-0051 §7 D310 admission order (D326) is window profiles and name spills, detector incidents and detector/jank frames, RUM actions/errors/long tasks, RUM views, app events, then ordinary frames. RUM uses the install's locked day ledger. D327 admits an action and its first view snapshot with a single charge. Once the view has been admitted, subsequent actions pay their own byte cost. RUM losses count in `dropped.rum`.

Names commit on **admission to the spool**. The earlier encoder consumed the pending delta at encode time. Replay reads the already-admitted group's serialized definitions and bypasses daily admission. A missing daily admission leaves the watermark in place for the next window. The interner bounds this state to 4,096 pages, 16,384 named sites plus up to 1,024 fold sites, and 16,384 signal names (see `crates/gui/src/profile/site.rs`). Each table records a distinct ID once. At close, `dropped.pending_names` counts remaining definitions, an upper bound on unresolved references. The reader merges definitions across the session, including definitions after their first use.

| Regression test | Fails without the fix? | Observed failure |
|---|---|---|
| `field_send_c_daily_rum` | Yes | Bypassing the ledger admitted both RUM records at an exhausted cap. |
| `field_send_c_action_requires_view` | Yes | Charging only the action admitted records when the first view and action together did not fit. |
| `field_send_c_priority_frames_precede_events_ordinary_follow` | Yes | Combining ordinary and priority frames lost the jank record. Advancing the watermark at encode time left decoded page ID 19 undefined after the next day's admission. Removing the close count lost the single pending definition. |

Files touched for admission include `src/window.rs`, `src/worker.rs`, `src/spool.rs`, `src/rum.rs`, `src/worker/conserve.rs`, `src/testkit.rs` and the README.

### 888 — drain, rejection and close

The owner keeps the claims and queues consecutive groups for one endpoint. Groups within the limits stay whole. Oversized groups use the existing prefix acknowledgement and suffix rewrite. Retryable failures retain every group. A multi-group 400 or 413 schedules individual POSTs so only a group rejected individually is retired.

| Regression test | Fails without the fix? | Observed failure |
|---|---|---|
| `field_send_c_full_drain` | Yes | Restoring one group per POST required 52 requests. |
| `field_send_c_oversized_group_preserves_small_groups` | Yes | Removing whole-group packing split a three-record group. Request sizes changed from 1,000 / 999 / 6 to 1,000 / 1,000 / 5. |
| `field_send_c_generated_retries` | Yes | The original sender retried only one group in the failed POST. The fixed sender retained all eight offline groups, then delivered every ID once on successful replay. |
| `field_send_c_rejected_group_isolated` | Yes | Disabling individual retry retired both good groups along with the bad one. |
| `field_send_c_close_during_batch` | Yes | Restoring the 100 ms network wait made the measured close take 105 ms. The fixed wait reserves 20 ms for scheduling and cleanup. All four unacknowledged groups survived. |

The macOS debug loopback drain used 52 groups of 998,010 JSON bytes each, occupying about 99% of the 50 MiB spool. Before batching it took **52 POSTs in 624 ms**. The final run took **11 POSTs in 612 ms**. These single-run timings establish request reduction only. Delivery seeds **1, 17 and 71** passed, as did the existing conservation generator's seeds **1–24**, the interrupted-close checkpoints, the 1,250-log intake limit test and the prefix retry regression.

Files touched for delivery include `src/worker.rs`, `src/spool.rs`, `src/worker/conserve.rs`, `src/testkit.rs`, `tests/intake.rs` and the README. Issues 819, 887 and 888 await review. FIELD-TOOL issue 897 requests a reader report for distinct unresolved referenced IDs. All sends used loopback.

The final scoped `tools/check.sh` passed with exit 0. Workspace checking, formatting, telemetry Clippy and the scoreboard ratchets passed. The scoreboard printed its existing engine-debt warning. The checkout is uncommitted.

## Round 2 report

- **Suffix durability (class 42).** A failed temp write or rename preserves the original group byte for byte. The owner can continue sending the suffix under the same claim. After a retryable refusal or restart the durable original is replayable, including an already acknowledged prefix. The other spool replacement paths (volume, carry, and retired-window recovery) already retain a durable source across failed renames. The loopback regression `field_send_c_suffix_survives_rewrite_failure_and_close` delivered zero tails on the original code and on a targeted revert. With the fix it retained the original through a 500 and close, and the next session delivered the tail once while the temp path was still blocked.
- **Close deadline (class 22).** The deadline starts as the owner handles Stop, before final spool work. The worker passes only the time remaining to `recv_timeout`. A 50 ms answer budget produced a 199.70 ms close on this Mac, so the final budget is 5 ms. The 20-round held-POST test reached 115.37 ms before the fix and 115.44 ms on targeted revert. Three consecutive fixed runs reached maxima of **44.118417 ms**, **44.824667 ms**, and **44.923334 ms**. All four groups stayed spooled in each of the 60 closes.
- All filtered `field_send_c_` tests passed, including delivery seeds 1, 17 and 71. Conservation seeds 1–24, the interrupted-close checkpoints and the successful prefix-rewrite regression also passed. Round 2 touched `src/spool.rs`, `src/worker.rs`, `tests/intake.rs` and this report. The midnight-ledger repro is filed as **issue 900, POST-RELEASE**.
- Scoped `tools/check.sh` passed (exit 0). Changes remain uncommitted for verification.
