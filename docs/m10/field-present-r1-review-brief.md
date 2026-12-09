You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn). The working tree is uncommitted.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-PRESENT-<your tag>. Disk is tight, so build only what you need.

Another agent (FIELD-ATTR) is editing crates/gui/src/{layout/,paint.rs,text/,scene.rs,profile.rs,profile/wire.rs,profile/wire/,profile/span.rs,profile/tally.rs,profile/site.rs,reactive/runtime.rs,engine/turn.rs} right now. If the build breaks briefly there, wait and retry; failures in those files are not this round's.

docs/api/gui.txt is known to be stale (issue 873) and will be regenerated at commit. Do not report it.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted.
   - You may create ONE file `crates/gui/tests/repro_<your-tag>.rs` (an integration test using the public API).
   - Run only that target: `cargo test -p gui --features testing --test repro_<your-tag>`.
   - Paste the output, then DELETE the file before you finish.
   - If the scenario needs crate-private API, give the repro as a unit test with its module and mark it "not run: needs private API". It still needs the full code path.

A finding without a repro is at most PLAUSIBLE. Performance findings need a measured number. Say plainly when a repro did not reproduce, and drop that finding.

SCOPE. FIELD-PRESENT is ADR-0051 §4.3, §10 and §14 row 5, with decisions D300 and D316 (docs/decisions.tsv; read D316 in full). It covers:
- A 64 B PresentRecord v2, one per render-thread present, recorded in release builds too. `present_seq` sits at byte 56.
- Shown-by: every input maps to exactly one present that first shows it. Each present carries its exact member list (`input_seq`, `arrival_ns`). Failed draws carry inputs forward. Storage pressure drops the whole present and counts it.
- GPU time joined by sequence (chunk/timing.rs tags sets by GPU frame).
- Scroll gestures as one unit (observe::ScrollGesture).
- `Timings::vsync` removed.
- input-to-shown.
- Displays and refresh exposed (window::DisplayInfo, issue 851).
- `Feed::presents` hands records to the consumer.

Rank a finding IMPORTANT only if it is a real bug inside that scope. Examples:
- an input with zero or two shown-by presents;
- a wrong or stale GPU time joined to a frame;
- a lost or double-counted present;
- a present or input dropped without being counted;
- allocation or a blocking lock per steady frame on the UI or render thread (D300);
- a panic;
- a hang;
- record bytes that disagree with the layout;
- a release build that records nothing.

Real problems outside that scope: OUT-OF-SCOPE, one line each. Minor issues: NIT. The verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways is in scope: it panics, calls back, is disposed while running, or answers late. Code built to defeat the engine is not.

CLASS. Tag each finding systemic / architectural / long-term / minor. For systemic or architectural findings, name the root cause in one line.

TINY NUMERIC DIFFERENCES are a NIT, unless they accumulate, break determinism, or flip a discrete outcome (such as which present an input belongs to).

Review FIELD-PRESENT round 1 (first review). Files:
- crates/gui/src/compositor/present.rs (new)
- compositor/present/tests.rs (new)
- compositor/{mod,thread}.rs
- gpu/mod.rs
- window.rs
- observe.rs
- inspect.rs
- profile/{record,pool,tests}.rs
- chunk/timing.rs
- app.rs
- field.rs
- devtools.rs
- crates/gui/tests/shown_frames.rs

The peer note and the test list are in docs/research-2026-12-10-field-present.md. See `git diff` and the untracked files under compositor/.

Claims:
1. D316 is implemented. In the issue-867 case (UI input 1, compositor wheel 2, UI input 3), the compositor present owns {2}, the UI present owns {1, 3}, and a renewal owns neither. The seeded referee passes 256 seeds. A first/count variant is caught on 203/256 seeds, and a broken grant rule on 178/256.
2. These went red before their fixes: the seed-1 failure, a 16-grant burst, and a resize fallback that claimed a wheel too early.
3. Delivering 4,096 mixed-route inputs over 256 presents allocates 0 times and drops 0 presents. 16 steady render draws allocate 0 times, with the Feed attached or detached. The five UI workloads show 0 added allocations, idle wakeups and dropped blocks.
4. All 27 filtered unit tests and 2 live Feed integration tests pass, plain and with GUI_COLD_CHECK=1. The release library compiles. The native resize check presented 27/27 AppKit sizes.
5. `Timings::vsync` is removed, and its readers in field.rs, devtools.rs and inspect.rs are updated.

Look for:
- docs/failure-classes.md classes this touches: ordering; per-window accounting (class 16); conservation through repair and folding; wire bounds before decode; lost wake; disposal mid-flight. Say which you probed.
- Inputs routed both ways (UI and compositor) under resize, occlusion, a failed or skipped draw, a window close, and two windows on one UI thread. Does each input get exactly one shown-by present? Do failed draws carry forward without duplication?
- GPU timing joined by sequence. Can a timing set be joined to the wrong frame when frames are dropped or reordered? Look at ring wraparound in chunk/timing.rs.
- Capacity limits in the preallocated handoff storage. What happens at overflow: counted drop, or a silent loss?
- A scroll gesture's start and end across wheel, momentum and trackpad phases.
- Release build vs debug: is anything behind cfg(debug_assertions) that the ADR says must be in release?
- Whether each named test would still pass with its fix removed.

You may run: `cargo test -p gui --lib compositor::present`, `cargo test -p gui --lib profile::`, `cargo test -p gui --features testing --test shown_frames`, `cargo test -p gui --features testing --test field_obs_measure`, plus your repro target. Filter by test name where you can. Do not run whole crates.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. For each important finding give: class, code path (file:line), repro code, and repro output (or "not run: needs private API"). Confirm your repro file is deleted. Be concise.
