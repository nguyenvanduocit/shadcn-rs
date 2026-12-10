You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn; crates/gui-display is the ONLY crate allowed to hold unsafe code, ADR-0029), uncommitted working tree.

STRICTLY READ-ONLY, except ONE repro file `crates/gui/tests/repro_<your-tag>.rs` (or `crates/gui-display/tests/repro_<your-tag>.rs`) that you run alone and DELETE before you finish. Do not change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-INSTR-THREAD. Never write to /tmp. Other agents are editing many gui files right now (profile, clock.rs, canvas, text, clip.rs, interact/focus/layout, app.rs/compositor/testing, gui-telemetry); the gui crate or its test targets (e.g. tests/steady_instr_measure.rs) may briefly fail to compile: wait and retry; those failures are not this round's.

EVIDENCE. Every IMPORTANT finding needs: the code path (file:line), a repro test in full, and its run output pasted. Without a repro it is at most PLAUSIBLE. Drop findings that do not reproduce.

SCOPE. This task's original scope is: on macOS Apple silicon, gui::instructions counts the calling thread's instructions via thread_selfcounts (no root) instead of the whole process, with the FFI confined to crates/gui-display as a safe wrapper (ADR-0029 site rules), falling back to the process count where per-thread is refused; bench.sh states the scope. Design input: docs/research-2026-12-10-gpui-hang-journal.md R11; peer references/gpui/crates/bench_metrics/src/bench_metrics.rs:657-665 and its test ~:2191; decision D334. IMPORTANT only for real bugs inside that scope; OUT-OF-SCOPE one line each; NIT for minor. Verdict PASS when no IMPORTANT.

CLASS: systemic / architectural / long-term / minor (root cause in one line for the first two).

Review INSTR-THREAD round 1 (first review). Files: crates/gui-display/src/counts.rs (new), crates/gui-display/src/lib.rs, crates/gui-display/tests/sites.rs, crates/gui/src/instructions.rs, crates/shadcn/bench.sh (see `git diff` and the new file).

Claims (from the engineer):
1. FFI in crates/gui-display/src/counts.rs (ADR-0029 site 21): one `unsafe extern "C"` block with `#[expect(unsafe_code)]` and a `// SAFETY:` note, declaring `safe fn thread_selfcounts(kind, &mut [u64; 2], size)`, so no unsafe blocks. lib.rs exports `thread_instructions() -> Option<u64>`, None when refused or 0 (Intel, VM). tests/sites.rs lists counts.rs (0 blocks, 1 declaration), 8 tests pass.
2. instructions.rs: macOS Inner is an enum Thread | Process(pid); open() picks Thread when thread_instructions() is available; scope() names it ("this thread, user and kernel" / "the whole process (per-thread counts refused: Intel or a VM)" / Linux "this thread, user space").
3. Tests red then green: other_threads_do_not_move_the_calling_threads_count (before: the sleeping caller counted 2,963,231,438 instructions while another thread spun), macos_counts_the_thread_where_the_os_allows; all 3 instructions:: tests pass.

Look for:
- Soundness of declaring the foreign fn `safe`: is thread_selfcounts's real signature (kind constant, buffer type, size argument) exactly what is declared? Can any argument the safe wrapper accepts make the C side write out of bounds or read invalid memory? Is the symbol private API that may be absent on some macOS versions — does a missing symbol fail at link/load time (crashing every app on that OS) rather than returning None? Compare with how gpui declares and guards it.
- Kind/selector correctness: does the counter actually return instructions (not cycles), user+kernel as claimed? Does it count the calling thread only?
- Fallback: Intel / Rosetta / VM paths return None and fall back; no panic in library code.
- ADR-0029 site rules: site list, SAFETY comment content, lint expectation scope; nothing unsafe outside gui-display.
- Whether each test would still pass with the fix removed; is the "other threads" test flaky (timing, scheduler)?

You may run: `SHADCN_RS_AGENT=REVIEW-INSTR-THREAD cargo test -p gui --lib instructions::`, `cargo test -p gui-display --test sites`, and your repro. No full suites.

Final answer: verdict PASS or FAIL, findings ranked important / plausible / nit / out-of-scope, each important with class, code path, repro code and output. Confirm the repro file is deleted. Be concise.
