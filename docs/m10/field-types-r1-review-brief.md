You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Disk is tight, so build only what you need. Other agents are editing crates/gui/src/compositor/, crates/gui/src/gpu/, crates/gui/src/window.rs, crates/gui-display/ and Cargo.lock right now (RESIZE-SYNC). If the build breaks briefly, wait and retry. Failures in those areas are not this round's. Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-FIELD-TYPES-<your tag>.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted. The module is crate-private (`pub(crate)`), so give the repro as a unit test: you may create ONE file `crates/gui/src/profile/repro_<your-tag>.rs`, add exactly one line `#[cfg(test)] mod repro_<your-tag>;` at the end of crates/gui/src/profile.rs, run only `cargo test -p gui --lib profile::repro_<your-tag>`, paste the output, then DELETE the file and REMOVE that line before you finish. Touch nothing else.
A finding without a repro run is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number (a counter, a timing or an allocation count), not an estimate. Say so plainly when a repro did not reproduce; drop that finding.

SCOPE. This task's original scope is: the `gui::profile` types of ADR-0051 (docs/adr/0051-field-data-explains-every-frame.md §3, §4, §3.7 detector rules, §8 folded profile, §9 budget as decided in D300): site/name/page interners, Cause (the ADR's "why"), Op/Phase/outcome, the span guard and per-frame tally, FrameRecord/PresentRecord and the attribution block encodings, the window profile fold, and the pure detector rules. Nothing is wired into the engine yet (that is FIELD-WIRE and later). Rank a finding IMPORTANT only if it is a real bug or real performance/allocation problem INSIDE that scope. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. Verdict is PASS when there are no IMPORTANT findings. Decisions: D291, D292, D293, D298, D299, D300 in docs/decisions.tsv.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways is in scope: it panics, calls back into the engine, is disposed while running, or answers late. App code built to defeat the engine is not: mem::forget on an engine guard, a check opened inside PartialEq/Debug/Hash, interior mutability hidden in a value the engine was told is immutable, a destructor that reschedules itself without end. For those, check only that the engine reports a fault naming the cause; a wrong result behind such code is a NIT.

CLASS. Also tag every finding with a class:
- systemic: the same kind of bug appears in many places or paths.
- architectural: a design or ownership flaw, where the right fix is a redesign.
- long-term: debt or a risk that grows with scale or time (memory, performance, maintainability).
- minor: a local, one-off issue.
For each systemic or architectural finding, name the root cause in one line.

TINY NUMERIC DIFFERENCES. A difference far below what can be seen is a NIT at most. It is IMPORTANT only if it accumulates, breaks determinism, or flips a discrete outcome.

Review FIELD-TYPES round 1 (first review). Files: crates/gui/src/profile.rs, crates/gui/src/profile/{site,tally,span,record,fold,detect,tests}.rs, the module line in crates/gui/src/lib.rs.

Claims:
1. `Cause` packs a 4-bit kind and 28-bit id; raw 0 = unknown; one constructor per kind; `CauseKind::bit()` gives frame cause bits.
2. Interners never clear and never reuse an id; `Sites` is a trie capped at 16,384 named sites, folding past the cap into `<parent>>…` and counting folds; `Names` ≤ 16,384; `Pages` ≤ 4,096; `since()` gives name-table deltas.
3. `Tally`: 1,024 entries behind a 2,048-slot index, allocated once, reset only through touched entries; when full it folds a key in two levels ((<other>, cause kind, phase, op), then (<other>, phase, op) with 220 reserved slots); every op counted exactly once.
4. `Profiler`/`Span`: 64-deep stack, self time = span time minus timed children; borrow never held across user code; spans past the depth counted not timed; an out-of-order close is repaired and counted in `Faults`, never panics. Time read as `clock::nanos(Instant::now())`.
5. Records: FrameRecord 384 B, PresentRecord 64 B, block header 8 B + 28 B per entry, ≤ 256 entries; too-big values clipped and flagged, never wrapped; block folds least self time first and counts folded ops; `top_entries` ties broken by (site, op); sizes/offsets checked at compile time.
6. `Profile` fold: keyed page × cause × phase × site × op; byte share measured on the varint encoding; over the share, least self time folds first into (page, phase) then (<other> page, phase); totals kept, folds counted; `TooSmall` if even fully folded cannot fit.
7. Detectors: six rules as pure functions with constant floors; `History` keeps 8 records plus per-detector times of the last two frames that met the condition, so "3 within 1 s" reaches past the 8-record history (regression test `repeats_within_a_second_reach_past_the_record_history`).
8. 35 tests in crates/gui/src/profile/tests.rs; failure-class tests (classes 1, 2, 3, 4, 13, 20, 24, 25 and the new "work charged where it was paid, not where it was caused") were each shown to fail against a deliberately broken variant.
9. No allocation on a steady frame (`class13_steady_frame_allocates_nothing`).

Look for:
- Every class in docs/failure-classes.md that this change touches. Say which ones you probed. If a finding fits no class there, propose a new class: its name, the question it asks, and this finding as its example.
- Conservation: can any op, count or nanosecond be lost or double-counted across tally folds, block folds, profile folds, or span repair? Do totals in a folded profile equal the unfolded totals?
- Encoding: little-endian layouts match ADR-0051 §4 as amended by the fixtures README (tools/fixtures/field/README.md documents the offsets the decoder in tools/field_profile.py reads); clipping vs wrapping at every narrowing; decode of truncated or corrupted input returns an error and never panics; varint edge cases (u64 max).
- Determinism: fold order, tie-breaks, interner order — two runs with the same inputs must encode byte-identical output; nothing depends on HashMap iteration order (the workspace bans std HashMap/HashSet; see gui::hash).
- Span guard under panic/unwind, re-entrancy (a span opened inside a span opened by a callback), depth overflow, guards dropped out of order, a guard leaked with mem::forget (threat model: fault only).
- Bounds: interner caps, tally capacity, block entry cap, profile byte share — all hard, none unbounded; memory per session.
- Allocation on the hot path (UI thread per frame) against D300: 0 allocations per steady frame.
- Detector rules: false positives on ordinary frames (class 20), the time-window logic, frame-number vs position (class 24), forgiven waits (class 25).
- The generic-fn rule (AGENTS.md): a generic fn in gui taking a closure only boxes or forwards it.
- Whether the tests prove their claims (would each still pass with the code under test deliberately broken?).

You may run: `cargo test -p gui --lib profile::` and your own repro target as above. No other test runs.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro code, repro output. Confirm your repro file is deleted and the mod line removed. Be concise.
