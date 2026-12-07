# Wave C (a) scroll — fix round 6 (root cause; no round cap for important). Reviews r6: Codex FAIL 9 (/tmp/m10/wavec-a-codex-r6.md), Opus FAIL 1 + nits (confirmed claims 1–6 except thumb drag; LOGICAL rollback sound). Rules: /tmp/m10/rules.md, AGENTS.md — name mental models, read references/ (Chromium input/scroll, winit, AppKit docs), papers (Kulkarni HLC 2014; Shapiro et al. CRDT LWW-register 2011), cite them.

Six rounds in, stamps still leak at one entry point after another. Stop patching entries: make it structural.

## Root cause 1 — the cause stamp is optional, so every new path forgets it (Codex 1, 2, 4, 5; Opus I1, nits 1, 2, 8)
Decision: the stamp is part of the type, not a context someone may forget to open.
- Every platform input enters as a value carrying its OS time (`at`) — keys and touches too (Opus nit 2: Platform::send window.rs:1027 uses Instant::now and drops `at`).
- Anything that holds input for later (HeldMoves resampling window.rs:361/564; native MayBegin→Began; touch contact-down → pan start interact.rs:919/3229; text caret reveal deferred to layout edit.rs:550; owner on_wheel callbacks at commit intake interact.rs:1860; the smooth-wheel predictor's cumulative delta compositor/scroll.rs:749) stores the cause stamp WITH the held thing and replays it with it. A gesture's start stamp is the stamp of its first contact (MayBegin / contact-down / first sample), never overwritten by a later begin.
- `tick()` as a fallback for input-caused writes is removed: the only stamp-less writes are program writes, which take the clock. Make the input dispatch API require the stamp so the compiler finds every path. Audit with grep and list every entry in the report.
- Predictor (Codex 1): owed motion is split at a jump — samples stamped before a jump never contribute after it; a test with two samples between ticks asserting exactly 2030.
Tests: each Codex/Opus scenario through the real UI loop (not by wrapping caused_by in the test): HeldMoves drag, MayBegin/jump/Began, contact-down/jump/move, caret reveal, Codex 1 exact offset.

## Root cause 2 — revision used as causal stamp (Codex 3)
put writes and next_generation promotes an older cause to old+1, so a queued handler's write beats a newer program jump. Decision: a scroll position is a last-writer-wins register keyed by HLC stamp (Shapiro LWW-register): every write carries its cause stamp and is applied iff stamp > the register's stamp — in put, in the latch, everywhere one rule (`jumped_after`). No promotion. Test: Codex's scenario → 500 stands.

## Root cause 3 — the clock can go backward live (Codex 9)
clock::script(Duration::ZERO) after a jump at 10 s → stamps near 0 below handle generations. Decision: LOGICAL never decreases outside a fork rollback; script() resets physical time only, HLC max(physical, last+1) keeps order. Test: Codex's scenario wheels after the reset.

## Root cause 4 — native pairing is a heuristic (Codex 6; Opus nit 7)
Six rounds of pairing fixes. Decision: take option (a) from r5 now — gui-display takes scroll events for our windows directly (the monitor returns nil for events it consumed and feeds them, with their own phase/momentum phase/timestamp, into gui's input), so no pairing exists. Read winit 0.30 macOS view code in references/ (or the vendored crate source) to confirm no double delivery; update ADR-0029 site table, sites.rs, safety comments. Tests: zero-delta end/begin in one window never cross; no double delivery.

## Root cause 5 — render-thread cost and memory under stall (Codex 7, 8; Opus nits 5, 6)
- Held compositor-owned scroller: reachability, generation and target index come from compose (kept per committed hit table, updated O(changed)), never scanned per sample or per tick; HeldHits::reaches does not rebuild a 20k set per new hit table. Test: 20,000 scroll containers, last held, direct compositor path, samples interleaved with commits — O(1)/O(log N) per sample on the render thread.
- Owed memory under a stalled UI must be bounded. Per-input entries are only needed where a jump may later be stamped between them; bound it (e.g. merge adjacent entries beyond a fixed cap, documenting the precision lost, or a better scheme you find with evidence). Test: 10,000 notches stalled → entries ≤ cap, final offset correct.
- Codex nit: speed estimation allocates a temp Vec per send (scroll.rs:653) — one pass, no allocation.

## Long-term (Opus nit 3)
Consider separating HLC physical l and logical c fields (Kulkarni) so no time consumer can mistake an order for a duration; if you keep folding, every place that derives a duration from stamps must go through one helper with the MIN_DELTA guard. Decide and say why.

Files others edit now: clip agent (clip.rs, gpu/*, devtools.rs, app.rs, compositor/mod.rs on_screen/Seen/timeline, thread.rs, window.rs rehover) — coordinate in compositor/mod.rs and window.rs with targeted edits; F1 (engine.rs, holder.rs, reactive, list/*, component.rs, focus.rs). Edit/Write only.
Each fix: a test failing without it (targeted revert of your own lines). Checks: fmt own files; clippy -p gui -p gui-display --all-targets -D warnings (note others'); Linux cross-check gui-display; narrow tests as last round, plus GUI_COLD_CHECK=1. Report: evidence, per root cause change + test + fails-without + files, command results, anything left.
