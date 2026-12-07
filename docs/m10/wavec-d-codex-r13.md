# Clip Codex r13 — FAIL 3 (public PoCs run debug/release/cold; full code: paseo get_agent_activity 03fc2207-95b1-4e37-878d-d757c9a92e95 limit 1)
1. hover_observer_sees_whole_chain (systemic): commit_hover writes child Interaction signal first (interact.rs:1750,1994 → 606/670 → signal.rs:377-385 flushes effects synchronously); an effect panic unwinds before paths/marks (2000-2001); later move outside leaves child hovered (true,false). Signal writes are user code (effects).
2. enter_after_panicking_leave (systemic): tell_hover takes the list (2008-2013), A's leave panics, B's enter dropped; B never told.
3. unchanged_ime_target (architectural, measured): ime_target recomputed per follow (window.rs:511-514, 523, 587; interact.rs:3798/3809; text/mod.rs:1818/1937, 1097-1133): 20 lines 8.85µs, 20k lines 3.81 ms per query (M4 release). Cache by (frame, focus, text rev, caret, selection) or compute only on change.
NIT: lint exempts whole line on allowed substring (shown_reads.rs:107-109); destructuring bypass.
Out of scope: the two red lib tests pass individually; not caused by window.rs follow.
