You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn; gui-telemetry sends field data). The working tree is uncommitted.

READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-DETECT-<your tag>`. Another task, FIELD-SEND-B, has uncommitted changes in crates/gui-telemetry that are reviewed separately. Failures there are not this round's. Leave crates/gui/src/mailbox.rs and crates/shadcn/src/run.rs alone: another agent owns those diffs.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted.
   - Create ONE file, `crates/gui/tests/repro_<your tag>.rs` (an integration test using the public API plus the `testing` feature).
   - Run only that target: `cargo test -p gui --features testing --test repro_<tag>`.
   - Paste the output, then DELETE the file before you finish.
   - If the scenario needs crate-private API, give it as a unit test, name the module it belongs in, and mark it "not run: needs private API". It still needs the full code path.

A finding without a repro run is at most PLAUSIBLE. Performance findings need a measured number. If a repro did not reproduce, say so and drop the finding.

SCOPE. FIELD-DETECT's original scope (ADR-0051 §3.7 and §14 row 6, decisions D318 and D319 in docs/decisions.tsv) has four parts:
- The six field detectors set their bit in each frame record: steady-redraw, scroll-row-work, remount and waste at frame end on the UI thread; over-budget and input-latency in the join pass that gui-telemetry's worker runs through `gui::profile::Joiner`.
- Issue 841, remount counting.
- Issue 853, the engine's own text edits carry an Input cause.
- Failure-class tests 20, 24, 26 and the new 40.

Rank a finding IMPORTANT only if it is a real bug or a real performance or allocation problem INSIDE that scope. The two main kinds:
- A detector that fires during ordinary operation (class 20) or misses its condition.
- A wrong join, a lost or misattributed present or gesture, or UI-thread allocation or added work beyond D300/D317 (App Data ≤ 25 µs and ≤ 1.5%, field_alloc 0).

Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. The verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways is in scope: it panics, calls back into the engine, is disposed while running, or answers late. App code built to defeat the engine is not.

CLASS. Tag every finding systemic, architectural, long-term or minor. For a systemic or architectural finding, name the root cause in one line.

TINY NUMERIC DIFFERENCES. Sub-visible float differences are a NIT unless they drift, break determinism, or flip a discrete outcome. A detector bit counts as a discrete outcome.

Review FIELD-DETECT round 1 (first review). The engineer's report, with every file and test name, is in docs/m10/handoff-field-detect.md under "Round 1 implementation report".

Main files:
- crates/gui/src/profile/{detect.rs, wire.rs, wire/detectors.rs, pool.rs, record.rs, span.rs}, profile.rs
- crates/gui/src/compositor/{present.rs, thread.rs}, observe.rs, window.rs, app.rs, interact.rs
- crates/gui/src/component.rs, component/control.rs
- crates/gui/src/layout/{mod,frame,patch,place}.rs, layout/engine/{mod,attr}.rs, paint.rs
- docs/failure-classes.md (class 40), ADR-0051 §3.7 as-built.

Claims:
1. The frame-end pass runs steady-redraw, scroll-row-work, remount and waste on the finished record before publication, with a fixed per-window history. Rules that need repeats find frames by number and time.
2. `Joiner::join` matches by commit. It writes shown, GPU, render and input-to-shown time, missed vblanks and the jank class. It keeps the frame-end bits and sets bits 8 and 16. Only Click, Key and Text members trigger bit 16. An unmatched frame is left byte-identical. `unshown` finishes a frame no present shows.
3. Remount, issue 841: each window remembers 32 removed logical places until frame end. A keyed row matches by logical key and occurrence, and overflow folds into OTHER. Same-named components in different tab panels or rows do not match.
4. Issue 853: key editing, IME preedit and IME commit open an Input op at the focused node.
5. Gesture latency (D319):
   - The present carries its draw interval, typed members and the finished gesture in process. Present v2 stays 64 B.
   - `Joiner::shown` sets flag 64.
   - The last gesture present is held until latch expiry. A window close flushes it.
   - Failed draws past the 8-slot ledger are counted in `presents_dropped` while the held present is kept.
6. RESIDENT and ENTERING flags on virtual rows use a compact epoch carried with the node, with no per-row allocation.
7. Class 20 is silent on five gui workloads, three gallery pages (Tabs, Select, Accordion) and the structure, layout and reactive generators. Classes 24 and 26 and the new 40 are tested.
8. D300/D317 hold: five release runs at about 11.2 µs App Data, ≤ 0.69%, zero field allocations.

Look for:
- Every class in docs/failure-classes.md that this change touches. Say which ones you probed. If a finding fits no class, propose a new one.
- False positives in ordinary use (class 20):
  - an animation, caret blink or timer frame judged steady-redraw;
  - a scroll with a sticky header or scrollbar judged scroll-row-work;
  - a show toggled across frames counted as a remount;
  - unchanged bindings on a normal edit judged waste.
- False negatives: a real per-row op while scrolling, or a real same-frame remount via `each`, `show` or `dynamic_view`.
- Join correctness:
  - presents out of order, or a present before its frame;
  - two windows interleaved;
  - a commit gap;
  - compositor-only presents;
  - the oldest-member latency rule;
  - a gesture forced to end;
  - a window closed while a present is held.
- Bounded memory: 32 remembered places, 8-slot ledger, history. Check whether overflow or reset can attribute to the wrong frame or leak across windows.
- UI-thread cost: any new allocation, hashing or O(rows) work per frame in layout, paint or control.rs.
- Whether the tests prove their claims: would each still pass with the fix removed?
- A new or changed generic fn over a closure or element in gui (D262/D269 erase-at-edge rule).

You may run:
- `cargo test -p gui --lib <filter>` and `cargo test -p gui --features testing --test <field_obs_measure|shown_frames> <filter>`, also with `GUI_COLD_CHECK=1`;
- your own repro target.

No full suites.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. For each important finding give its class, code path (file:line), repro code and repro output. Confirm your repro file is deleted. Be concise.
