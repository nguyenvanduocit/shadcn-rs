Codex Astra r5 on wave C (a): FAIL 8 (264 cold-check tests, 58 integration tests pass; traces)
1. zero-delta Began over a plain list stops fling but routing picks no target and discards the start time; UI jumps before first nonzero Changed → that sample starts a new latch, moves away from target. compositor/mod.rs:843.
2. precise WheelPhase::None samples go through predictor with went.began: second sample after a jump carries the first's stamp → dropped on rebase though it arrived after the jump. compositor/mod.rs:873, compositor/scroll.rs:145.
3. generation vs stamp mixing: two jumps on A at t=100 give generation 101; input for B stamped 101 from LAST_JUMP; B's first jump gets generation 100 from B's history → B's earlier input reapplied over its later jump. scroll.rs:95, 108.
4. queued touch pan: first pan step calls input_nanos() at dispatch, not the touch's arrival stamp → pan queued before a jump gets a post-jump stamp. window.rs:436, interact.rs:3217.
5. scrollbar wheel callback (scroll_area.rs:913 calls scroll_to) runs outside caused_by → jump stamped late, drops a later physical turn. interact.rs:2745.
6. native pairing: zero-delta Ended consumed by another responder then zero-delta Began in same window within 500 ms matches stale; momentum begin deferred > 500 ms discarded → Started read as fingers. gui-display/scroll.rs:166, window.rs:1283.
7. held gesture: render thread validates forwarded target with hits.iter().any (20,000 per sample). compositor/mod.rs:924. Test bypasses it.
8. stalled UI: scroll_node folds full outstanding history before+after append → Θ(N²) work, Θ(N) entries. compositor/scroll.rs:106, 469.
Root (my merge): stamps assigned at dispatch time rather than carried from the input's origin (2, 4, 5); generations mint from per-handle history while stamps read a global watermark (3) — two clocks; owed history re-folded instead of kept as a running sum (8); native pairing heuristics (6) — the event identity is not available from winit.
