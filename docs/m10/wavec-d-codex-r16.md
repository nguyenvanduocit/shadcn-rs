# Clip review r16 — Codex (paseo c495ccf8-5bca-4bb2-bd12-968ad236bb56, get_agent_activity limit 1 for full code). FAIL 8 important, 9 repros run.
1 SYSTEMIC: first-use bound setter panics → contained (binding.rs:222) but no `last` → replay falls back to op.apply (binding.rs:355-357, value.rs:958/868) → getter called AGAIN uncontained → root fails (app.rs:739) → window blank. (2 calls, 0 nodes.)
2 ARCH: arbiter orders by arrival at raise: a Drop during the first panic's unwind calls a gated callback that panics "second"; caught first (turn.rs:244-247,265-267), original discarded at 269-275 → caller gets "second".
3 ARCH: live ToUi::Told setters (window.rs:721/729) commit without a dispatch (environment.rs:43-45) → effect runs bare (turn.rs:241-242); nested gated panic skips rest of effect. Replay wraps take_told in turn (app.rs:2264) → live ≠ replay.
4 ARCH: Pipeline::drop (app.rs:219-223) closes focus/drains before root drops → on_unmounted runs outside turn (component.rs:1757/1877, runtime.rs:586); continuation lost.
5 SYSTEMIC: timer without reactive owner keeps Here (clock.rs:490-500) after window close (focus.rs:246-249) → re-enters closed window (clock.rs:62, turn.rs:441-446) → disposed signal panic in B's turn.
6 SYSTEMIC: POST layout hooks (component.rs:2432/2361/2373, app.rs:768) and effect cleanups (effect.rs:103, runtime.rs:586) store bare closures → run in draining window.
7 ARCH: thread-wide FAULTS/HELD (component.rs:1120-1125,1153,1677) → B's cold check skipped silently (app.rs:1105).
8 ARCH: registry is a hand-declared sites! list; Derive built with raw Rc (component.rs:177-183) not registered; harness (dispatch_kinds.rs:986) can't discover unregistered kinds.
Passed: compose_alloc 3/3, interaction 39/39.
