# FIELD-SEND-C r1 review brief

You are an independent code reviewer. The repo is /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library;
the crate `gui-telemetry` sends field data to Datadog. You review its uncommitted working tree.

STRICTLY READ-ONLY, with one exception for a repro test (below).
- Do not edit any other file or change git state.
- Do not run cargo clean, and do not set CARGO_TARGET_DIR or use /tmp.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-SENDC-<your tag>.
- Never send to Datadog. Use the loopback intake in the tests (`testkit.rs`, `tests/intake.rs`).
- Other agents are editing tools/field_profile.py, tools/fixtures/field, crates/gui/src/mailbox.rs, refx.toml
  and docs/m10/measures.tsv. Those are not this round's.

EVIDENCE. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted. You may create ONE file,
   `crates/gui-telemetry/tests/repro_<your-tag>.rs`, using the public API and the testkit. Run only that
   target, paste the output, and DELETE the file before you finish. If the scenario needs crate-private API,
   give the repro as a unit test, name its module, and mark it "repro not run: needs private API".

A finding without a run repro is at most PLAUSIBLE. A performance finding needs a measured number.

SCOPE. The task's original scope covers issues 819, 887 and 888 (docs/issues.tsv; id = row number minus 1),
under D310, D322, D326 and D327 (docs/decisions.tsv) and ADR-0051 §7:
- no request over the intake limits (5 MB uncompressed, 1,000 logs), and no log over the per-log ceiling, on
  either the fresh path or the replay path;
- RUM bytes count in the daily ledger, in the D326 admission order, and an action is admitted only with its
  view (D327);
- names commit on admission, never on encode, and refused definitions are offered again later;
- consecutive spooled groups are batched per POST;
- retryable failures keep every group;
- a permanent 400 or 413 on a multi-group batch retires only a group rejected alone;
- close waits at most 100 ms (class 22);
- delivery is at-least-once and nothing is lost.

Rank a finding IMPORTANT only if it is a real bug or a real performance problem inside that scope. Report
problems outside it as OUT-OF-SCOPE, one line each. Minor issues are NIT. The verdict is PASS when there are no
IMPORTANT findings.

CLASS: tag each finding systemic, architectural, long-term or minor. For systemic and architectural findings,
name the root cause in one line.

Review FIELD-SEND-C round 1 (first review). The claims, tests and measurements are in
docs/m10/handoff-field-send-c.md, section "Round 1 report". Changed files:
- crates/gui-telemetry/src/{worker.rs, worker/conserve.rs, spool.rs, window.rs, rum.rs, testkit.rs}
- crates/gui-telemetry/tests/intake.rs
- crates/gui-telemetry/README.md
- the ADR-0051 §7 edits

Look for:
- Failure classes in docs/failure-classes.md that this change touches: 22 (close waits on the network), 41 (a
  bounded side table spilling), 42 (a retry that carries only part of a failed attempt's facts), 13 (unbounded
  growth), plus at-least-once and ordering. Say which classes you probed.
- Crash or kill mid-batch: a group acknowledged but not yet deleted; a spool rewrite of an oversized group's
  suffix racing a new append; a restart replaying a batch twice (allowed, at-least-once) versus losing one
  (not allowed).
- The daily ledger across a day boundary and across processes (the locked day file), with RUM, frames and a
  replay all charging it. Look for double charging on a replay of an already-admitted group.
- The name watermark: advancing on admission; a refused window followed by an admitted one; a restart in
  between (the spool holds the admitted delta; what does the next session's interner know?).
- Batch-size accounting: the JSON array framing and the compression; a batch exactly at 5 MB or 1,000 logs; one
  group alone over the limit.
- The 400/413 isolation: an individually retried group that then fails retryably; ordering of the resend.
- Whether each test would still pass with its fix removed, and whether the seeded delivery generator's referee
  is independent of the sender.

You may run filtered tests only, never a full suite, for example:
- `cargo test -p gui-telemetry --lib field_send_c`
- `cargo test -p gui-telemetry --test intake`
- your repro target

Final answer: the verdict, PASS or FAIL, then the findings ranked important / plausible / nit / out-of-scope.
Each important finding gives its class, code path, repro code and repro output. Confirm your repro file is
deleted. Be concise.
