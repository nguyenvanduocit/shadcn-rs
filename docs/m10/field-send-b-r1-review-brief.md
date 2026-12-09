You are an independent code reviewer. The repo is /Users/firegroup/projects/shadcn-rs, a Rust GUI library. The crate gui-telemetry sends a GUI app's field data (logs and RUM) to an HTTP intake. Review the uncommitted working tree.

READ-ONLY, with one exception for repro tests (below).
- Do not edit any other file, change git state, run cargo clean, or create extra target dirs.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-SENDB-<your tag>`.
- Never read `.env` or print a token. Make no network calls except to the localhost intake stub the tests use.
- Another task, FIELD-DETECT, has uncommitted changes in crates/gui. It is reviewed separately, and failures there are not this round's. This task calls FIELD-DETECT's `gui::profile::Joiner`, `Shows` and `Feed::presents` as its API.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step that breaks the invariant.
2. A repro test, given in full as a code block, with inputs, expected and actual results.
3. A run of that repro, with the observed output pasted.
   - Create ONE file, `crates/gui-telemetry/tests/repro_<your tag>.rs`.
   - Run only that target: `cargo test -p gui-telemetry --test repro_<tag>`.
   - Paste the output, then DELETE the file.
   - If the scenario needs crate-private API, give it as a unit test, name the module it belongs in, and mark it "not run: needs private API".
4. A finding without a repro run is at most PLAUSIBLE. Drop any finding whose repro did not reproduce.

SCOPE. FIELD-SEND-B's original scope is ADR-0051 §5, the §7 "RUM" table and §14 row 9, plus D316, D318 and D319 in docs/decisions.tsv and issues 862, 864, 871 and 882. It covers:
- one RUM view per page visit;
- RUM actions with join keys and input_kind;
- one scroll action per gesture;
- perf incidents (one per signature per session minute, a bounded frames blob, and a RUM error), built only from records finished by `Joiner::join` or `unshown`;
- frames blob v2;
- exactly-once spool sending between two live processes;
- the bound on the names drained at stop.

Rank a finding IMPORTANT only if it is a real bug inside that scope. That includes:
- data lost or sent twice;
- a wrong join key;
- an incident built before its record is finished;
- unbounded memory or volume past D310;
- a stuck claim that never recovers;
- a blocked app close.

Report problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. The verdict is PASS when there are no IMPORTANT findings.

CLASS. Tag every finding systemic, architectural, long-term or minor. For systemic and architectural findings, give the root cause in one line.

Review FIELD-SEND-B round 1 (first review). The engineer's report, with files and test names, is in docs/m10/handoff-field-send-b.md under "Engineer report". The files are crates/gui-telemetry/src/{rum.rs, incidents.rs, window.rs, worker.rs, worker/join.rs, encode.rs, spool.rs, lib.rs}, tests/{send.rs, delivery.rs}, README.md, and tools/fixtures/field/README.md.

Claims:
1. Each page visit gets its own RUM view id. Earlier views are kept for late actions (Home → Settings → Home gives 3 views).
2. Actions carry input_seq, arrival and shown times, the OS window and the present ids, and the session id equals the logs' session_id. Passwords stay masked.
3. A completed gesture becomes one scroll action with frames, missed, distance and p95.
4. Perf incidents are deduplicated by signature per session minute. Each carries resolved attribution and a bounded frame history. Present flag 64 produces a scroll-latency incident tied to its present and its first input.
5. Frames blob v2 carries an OS-window header and 12-byte membership entries. The worker calls `shown`, then `join`. An unmatched block is finished by `unshown` at a 64-frame or 1 s bound, or at shutdown. A present that arrives before its UI block is retained (`Shows::new`) and joined when the block drains.
6. Per-group OS file locks cover read, send, partial rewrite and eviction. A killed claim holder releases its group.
7. The README documents the names bound at stop, which accounts for escaping.

Look for:
- Join order and bounds: presents and blocks from two OS windows interleaved, a present that never comes, or a block that never comes. Check that the retained present and the unjoined-frame hold are bounded, with nothing kept forever.
- Incident timing: an incident or blob built from a record before join or unshown finished it. Also a dedup minute keyed on the wrong clock.
- RUM view and action edges: a page id with no name yet in the deltas, a late action for a closed view, a scroll gesture spanning a page change.
- Spool locks:
  - a crash between claim and send;
  - a partial rewrite racing a sender;
  - eviction of a claimed file;
  - Windows/Linux lock semantics (written to the same design; reason only, macOS is the test OS);
  - lock files left behind.
- Close path: does app close ever wait on the network or on a lock (failure class 22)?
- Volume: D310 per-minute and daily caps still hold with the new incident blobs and RUM events.
- Whether each test would still pass with its fix removed.

You may run `cargo test -p gui-telemetry --lib <filter>`, `cargo test -p gui-telemetry --test <send|delivery> <filter>` and your own repro target. Do not run full suites.

Final answer:
- The verdict, PASS or FAIL.
- The findings, ranked important, plausible, nit, then out-of-scope.
- For each important finding: its class, the code path, the repro code and the repro output.
- Confirmation that your repro file is deleted.

Be concise.
