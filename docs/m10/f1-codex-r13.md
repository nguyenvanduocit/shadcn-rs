# F1 Codex r13 — FAIL 4 (public PoCs run; full code: paseo get_agent_activity 5ff12e0f-d3df-4f7d-9450-5674e5d3062e limit 1)
1. hash_during_restore (architectural): ForkMap rollback re-inserts via map.insert (engine.rs:723) after cold cleared (2278) → user Hash runs live; LIVE 88 vs 1.
2. failed_release (systemic): result kept (2148) before run_when_live (1475) can panic after restore; close resumes unwind dropping `out` live (2104); LIVE 88.
3. suppressed_payload (systemic): secondary panic payload (drop_all 2217) dropped after restore when body panic wins (2186); payload Drop writes live 88.
4. empty_name (architectural): ALLOCATING exemption is the empty string (1908-1921); public shared_init("", ..) nested in a Shared init bypasses R4; Ok(9) vs live 1.
