You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn; gui-telemetry uploads field data; gui-display is the only crate allowed unsafe code, ADR-0029). The changes under review are in the uncommitted working tree.

READ-ONLY, with one exception for repro tests (below).
- Do not edit any other file, change git state, run cargo clean, or create extra target dirs.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-ACCEPT-<your tag>`.
- Never read `.env` or print a token. No network use except the localhost intake stubs the tests use. Do NOT run the live Datadog send.
- Leave the uncommitted diffs in crates/gui/src/mailbox.rs, refx.toml and docs/m10/measures.tsv alone. Another agent owns them.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step.
2. A repro test, given in full, with inputs, expected result and actual result.
3. A run of that repro, with the observed output pasted.

Create ONE file, `crates/<crate>/tests/repro_<your tag>.rs`, run only that target, then DELETE it. If the repro needs private API, give it as a unit test and mark it "not run: needs private API". A finding without a run is at most PLAUSIBLE. If a repro did not reproduce, drop the finding.

SCOPE. The original scope of FIELD-ACCEPT is ADR-0051 §11 and §14 row 11, plus issues 843, 886, 890 and 891, plus D324 (docs/decisions.tsv):
- The demo `crates/shadcn/examples/field_defects.rs` has four switchable defects. Each fires its detector, and the demo is silent with every switch off.
- The investigator test `crates/gui-telemetry/tests/investigator.rs` runs `tools/field.py` over the exact intake bytes and checks them against an independent seed referee.
- One live Datadog run, recorded in docs/m10/field-accept.md.
- Failure-class coverage for the §11.3 list.
- Engine fixes found on the way:
  - 843: record Setups equal report setups (class 26).
  - 890: the engine's own scroll offset write carries the Scroll cause.
  - 891: a remount carries the signal that drove the reconcile.
  - A missing Op::Remount entry.
- D324: `gui_telemetry::Events` (cloneable, nonblocking, a no-op when off). `shadcn::run`/`run_with` pass it to setup.
- A nonblocking event wake in profile/pool.rs.
- A testing-only wheel driver in gui-display.

Rank a finding IMPORTANT only if it is a real bug or a real performance/allocation problem INSIDE that scope. Examples:
- a wrong cause or site attribution;
- a detector that fires on ordinary work, or misses its defect;
- a referee that would pass a broken tool;
- a lost event wake, or an `Events::event` that blocks;
- unsafe code outside ADR-0029's rules;
- UI-thread allocation per steady frame (D300).

Known and filed, not this round's: issue 892, the startup frame 2 steady-redraw caused by renderer feedback being read one frame late, and issue 893.

Report problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. The verdict is PASS when there are no IMPORTANT findings.

USER CODE. App code that is wrong in ordinary ways is in scope: it panics, calls back into the engine, is disposed mid-flight, or answers late.

CLASS. Tag each finding as systemic, architectural, long-term or minor. For systemic and architectural findings, give the root cause in one line.

Review FIELD-ACCEPT round 1 (first review). The engineer's report is in docs/m10/handoff-field-accept.md, and the field note is docs/m10/field-accept.md.

Files:
- crates/shadcn/examples/field_defects.rs, crates/gui-telemetry/tests/{investigator.rs, support/field_defects.rs, support/field_referee.py, support/intake.rs}
- crates/gui-telemetry/src/{lib.rs, worker.rs, worker/conserve.rs}, crates/gui-telemetry/README.md
- crates/gui/src/{component.rs, component/control.rs, interact.rs, inspect.rs, testing.rs, layout/place.rs, profile/pool.rs, profile/wire/detectors.rs}
- crates/gui-display/src/macos.rs, crates/gui-display/tests/sites.rs
- crates/shadcn/src/run.rs and the callers that changed for D324, docs/api/shadcn.txt, tools/measures.txt

Claims:
1. All four defects fire at their frames, through a loopback intake and the tool. The referee rejects a renamed-site oracle. In the all-off settled frame, setups, bindings, shapes and chunks are zero.
2. 890: the engine's offset write during wheel dispatch is charged to the scroller with the Scroll cause. A wheel handler that writes an app signal keeps the Signal cause (`field_detect_app_wheel_handler_preserves_its_signal_cause`).
3. 891 and the Op::Remount entry: the remount is charged to `Signal(details.key)` at the remounted site. Its subtree setup is 88.2% of Build self time.
4. 843: setups are counted on entry, including one that unwinds, and the record agrees with the report.
5. D324 `Events`: no-op when off, delivered from a worker-thread clone, a full queue counted. Its wake is nonblocking, and a wake that races the worker's park is not lost.
6. The gui-display wheel driver uses the existing process-local AppKit posting site, adds no unsafe site, and sends began, changed, ended and momentum phases to the app's own window.
7. D300 holds: App Data 22,185 ns (1.17%), field_alloc 0.

Look for:
- The 890 rule: which writes count as the engine's own? Programmatic `ScrollHandle::scroll_to` from app code, keyboard scrolling, scrollbar drag and momentum must each get the right cause. Check that an ordinary list does not start firing scroll-row-work (class 20).
- 891: the cause when the remount happens in a later frame than the write, or through dynamic_view or show.
- The Events wake: a lost-wakeup race, a spurious busy loop, or unbounded growth.
- The referee's independence (class 11).
- Whether each test would still pass with its fix removed.
- Any new generic fn over a closure in gui or shadcn (D262/D269: erase at the edge), for example `run`'s setup.

You may run filtered tests only:
- `cargo test -p gui --lib <filter>` (also with `GUI_COLD_CHECK=1`)
- `cargo test -p gui-telemetry --test <investigator|send|intake|delivery> <filter>`
- `cargo test -p gui-telemetry --lib <filter>`
- your own repro

Do not run full suites.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. For each important finding give its class, code path, repro and output. Confirm that your repro file is deleted. Be concise.
