You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn). The work is in the uncommitted working tree on master.

**STRICTLY READ-ONLY**, with one exception for repro tests (see Evidence). Do not edit any other file. Do not change
git state, run cargo clean, or create extra target dirs. Never write to /tmp. Other agents are editing at the same
time:
- SLICE r2: crates/gui/src/component*, element.rs, members.rs, layout/, list/, lib.rs; primitives; shadcn select,
  tabs and command.
- ENGFIX: interact.rs, gpu/, chunk/.
- S9B: shadcn style files.

Their changes are not this round's. If the build breaks briefly, wait and retry.

**TESTING LIMIT** (D106). Run only narrow targets: `cargo test -p gui --test field_log`,
`cargo test -p gui --test field_incidents`, `cargo test -p gui --lib field`, single filters, and your own repro.
Run each plain and with `GUI_COLD_CHECK=1`. Never run `cargo test --workspace`, the stress suite, the bench, or a
full verdict.

**EVIDENCE.** No IMPORTANT finding may rest on reasoning alone. Each one carries:
1. the code path as file:line steps;
2. a repro test given in full;
3. a run of it, with the output pasted.

You may create ONE file, `crates/gui/tests/repro_<your-tag>.rs`. Run only that target, and DELETE it before you
finish. If the repro needs private API, give it as a unit test marked "not run: needs private API". A finding
without a run repro is at most PLAUSIBLE. Timing numbers are not evidence (the machine is loaded); allocation
and byte counts are.

**SCOPE.** Ledger task FIELD-REC implements ADR-0040 tasks FIELD-1, FIELD-2 and FIELD-3
(docs/adr/0040-field-reports-replay-into-tests.md, "Tasks" table and the sections they cite):
- FIELD-1, the field log v3 recorder: header, redaction on the recorder thread, a bounded channel with the lossy
  mark, flush, trailer, truncation cap, retention and index.tsv.
- FIELD-2, incidents and signatures: panic at the arbiter's top, a chained hook, hang, slow-input, faulted check,
  render failure, duplicate keys, abort from a missing trailer, report lines.
- FIELD-3, one frame digest per main frame.

The engineer's report is docs/m10/field-rec-r1-report.md; read it, and use `git diff HEAD` on the changed files:
- crates/gui/src/{field.rs (new), app.rs, clock.rs, compositor/input_log.rs, engine/turn.rs, random.rs, window.rs};
- crates/gui-tls/src/lib.rs;
- crates/gui/tests/{field_log.rs, field_incidents.rs}.

Rank a finding IMPORTANT only if it is a real bug inside this scope that an app using field recording would hit:
- typed text, IME text, paste content or a window title reaching the file (a privacy bug);
- the render or UI thread blocking on the recorder;
- an allocation per steady frame with recording off;
- a panic, a lost or corrupted session or index;
- a signature that is unstable across runs, or that changes when an unrelated line shifts;
- a missing incident for a covered kind;
- a digest that differs between identical runs, or does not change when layout output changes;
- user code that panics, re-enters, or is disposed mid-flight and leaves the engine wrong.

Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. Known and settled,
do not re-report:
- issue 117: the disk budget at display rate is settled at RELEASE;
- issue 118: qualified component names wait on K8.

**CLASS.** Tag each finding systemic, architectural, long-term or minor. Name the root cause for systemic and
architectural findings.

**LOOK FOR:**
- Every class in docs/failure-classes.md this touches: 1 (panic part-way), 3 (disposal), 13 (growth per frame),
  15 (state gated per mechanism), 16 (shared flag across owners: two windows, two apps in one process,
  parallel tests), 17 (a scarce process-wide resource: threads and files per session).
- The chained panic hook: install order, a hook replaced later by the app, recursion.
- Redaction completeness, including clipboard, accessibility values and IME preedit.
- Whether each claimed test still passes with its feature removed.

**FINAL ANSWER:** verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each
important finding has its class, code path, repro and output. Confirm your repro file is deleted. Be concise.
Also write your report to docs/m10/field-rec-r1-<codex|claude>.md if your tools allow writing it; otherwise return
it as your answer.
