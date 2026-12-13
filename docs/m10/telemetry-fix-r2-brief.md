# TELEMETRY-FIX r2 brief

**Lane and round.** Side lane, cap 2. This is the last round.

**Starting point.** The r1 review by an independent Codex reviewer is `docs/m10/review-telemetry-fix-r1-codex.md`. It returned FAIL with three IMPORTANT findings. #1079, the varint fix, passed and is done.

**Canonical references.**
- ADR-0051 §7: delivery is at-least-once, and the receiver deduplicates.
- The investigator's `Store.fresh` deduplicates logical deliveries.
- Library code never silently loses a value or counts one twice.

## 1. #1082: an in-flight group at exit is not a loss

**Problem.** `Worker::finish` (worker.rs ~718) drains every memory group into `Loss::Spool`, including the POST that is still in flight. The receiver may already have committed that POST. Counting it as dropped then double-counts a delivered session.

**Rule.** At exit, a group falls into one of three cases:
- **Not sent:** count it as a spool loss, as r1 did.
- **Sent, answer pending:** delivery is uncertain, not lost.
  - If the carry file accepts writes, keep the group there so the next session offers it again. The receiver deduplicates, so the resend is safe.
  - If the carry file refuses writes too, count the group in a separate *uncertain* counter, never in `spool`. Report it on stderr with the others.
- **Answered:** nothing to count.

**Tests.** Each test must be red on the r1 code.
- Port the reviewer's repro as a permanent test: a regular file at the spool path, a loopback receiver that reads the POST and holds the 202, then drop. Assert `spool 0`, and assert that the group is either carried or counted as uncertain.
- The existing test that drains the ACK before close stays.

## 2. #1083: the client timeout races the stub

**Problem.** A real 5 s client timeout can fire before the stub signals that it received the request. Seed 17 fails when the first request is held for 6 s.

**Fix.** The test must not depend on wall time. Drive the pending-flight case through a controlled transport answer from the testkit (an injected transport, or the timeout through `gui::clock`), so the test decides when the answer or the timeout arrives.

**Test.** Port the reviewer's 6 s relay case as a deterministic case. Script it so the timeout lands before the receipt, and assert the correct outcome. That case must have been red before the fix.

## 3. #1036 / #1083: check that the right group is replayed

**Problem.** The helper accepts any repeated ID whose payload matches. The physical trace `[0, 2, 2]` passes even though the ACK for ID 0 was the one lost.

**Fix.**
- Record which committed batch had its ACK suppressed.
- Assert that exactly that batch's payloads recur physically.
- Assert that no acknowledged group is replayed.
- Keep the first-delivery order check.

**Test.** A helper self-test feeds `[0, 2, 2]` with the ACK for 0 lost, and must reject it.

## Rules

- Run filtered tests only, plain and with `GUI_COLD_CHECK=1`, using `SHADCN_RS_AGENT=TELEMETRY-FIX`.
- Run the scoped `tools/check.sh`.
- Do not change files outside `crates/gui-telemetry` and `tools/field_profile.py` without claiming them first.
- When done, add an "r2" section to `docs/m10/telemetry-fix-handoff.md`.
