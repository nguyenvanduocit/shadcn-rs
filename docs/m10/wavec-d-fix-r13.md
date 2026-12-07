# Clip tree — fix round 13. Reviews r13: Codex FAIL 3 (public PoCs, debug/release/cold; /tmp/m10/wavec-d-codex-r13.md; full code via paseo get_agent_activity 03fc2207-95b1-4e37-878d-d757c9a92e95 limit 1), Opus FAIL 2 (= Codex 2 and 3, PoC run, measured).
FIRST STEP: the PoCs as regression tests (perf as a bounded count of layouts + timing recorded), shown failing.

## Hover: finish the transaction (Codex 1, Codex 2 = Opus I1)
Round 12's "commit, then tell" missed two kinds of user code:
- Writing an Interaction signal is user code: it flushes effects synchronously (reactive/signal.rs:377-385). So the commit must run all hover writes (flags, paths, marks, `was`) inside ONE `reactive::batch` (reactive/mod.rs:76), so effects see the whole chain and run only after every write. If a batched flush panics, the state is already whole.
- Telling: run EVERY gathered handler, each under its own catch, then resume the first panic. Use the existing `component::each_to_completion` (component.rs:1722), as component callbacks do. Chrome reports a listener exception and still dispatches to the other elements.
Order: commit (batched writes) → effects flush (end of batch) → tell all → resume first panic. State that rule in ADR-0015 as the hover transaction, citing these two PoCs. Check every other dispatcher that commits and then calls several handlers (press/release, focus in/out, drag enter/leave, devtools) for the same two gaps; use the same helper, or say why it does not apply.
Tests: Codex hover_observer_sees_whole_chain ((false,false) after leaving), Codex enter_after_panicking_leave / Opus a_panicking_leave_skips_the_next_enter_forever (log has ('B', true)).

## IME target: compute only on change (Codex 3 = Opus I2, measured 3.81 ms/20 ms per call at 20k lines, ~1.7 ms per input at 2k)
Round 12 moved ime_target into follow, which runs on every wake. Make its cost O(1) when nothing changed: key it by (shown frame id or text record generation, focused node, field text revision, caret/selection/preedit), and recompute only when the key changes. Better still, read the caret rect from the shown frame's text record (ShownText::Field already holds the caret and its laid-out text; the IME rect is what the frame on screen shows), so no relayout happens on the UI thread at all. Measure: 20k-line field, many equal follows → no layout after the first; record per-call times in ADR-0015.

## Nits / plausible
- Lint: an exempt substring no longer hides the whole line (check each match position); catch destructuring `FrameNode { bounds, .. }`; add clip helpers (hit_in, clip_box, hit_box) to HELPERS. Type-private fields remain deferred — record it in docs/open-issues-2026-11-23-wave-c.md with the slice that will do it.
- paint.rs:848 scrolls() doc: it is the content transform id.
- Run the GUI_COLD_CHECK=1 suites this time (Opus could not: compose_alloc 711 s debug — run it in release if that is the CI setting; check .github/workflows/ci.yml).

Files others edit: scroll (compositor/*, window.rs loop, app.rs message path, input_log/replay), F1 r13 (engine.rs, holder.rs, reactive/*). window.rs follow is yours; targeted edits.
Checks: fail-without; fmt own lines; clippy -p gui --all-targets -D warnings; gui lib filters plain + GUI_COLD_CHECK=1; shown_frames, shown_reads, presented_routing, compose_alloc, layers, interaction; process_state every_kept_closure_is_reviewed (HoverHandler in interact.rs is yours — review it into the lint's table or fix).
Report as before.
