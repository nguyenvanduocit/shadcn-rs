# Scroll Codex r13 — FAIL 5 (6 public repros failing, debug plain+cold; full code: paseo get_agent_activity fe1d0fd8-a88f-4d92-a128-137e87d6b8b0 limit 1)
1. fling_recovery (arch): settle_gesture (thread.rs:679/805 → scroll.rs:668) applies only rest() (306), discards the running fling (647): 53.01 vs 295.25.
2. terminal_fallback (arch): after REBUILD limit (thread.rs:854→839 Failed) UI requests Quit (window.rs:692, 1787); fallback input lost; contradicts ADR-0033:183.
3. fine_motion (systemic): quantise-before-accumulate, no remainder (input_log.rs:1474, scroll.rs:594/73/637): 1024×1/1024 px → 0.
4. deep_scroll/off_grid_jump (systemic): predictor marks step applied (707/709) while absolute f32 offset rounding (514-521) reports 0; result depends on frame schedule (36,000,000 vs +40; 0.099998474 vs 0.1). Virtual list 1M rows OK (control passes).
5. retired_mail (systemic): disposed mailbox handler retained until a wake at its address (mailbox.rs:173/190/200/277; window.rs:735).
Matrix gaps: synthesized fling, 4th panic, ownership check allows zero owners (replay.rs:1562), frame compare skips missing (2668), latency pools/empty=0 (2753).
Render-created ScrollHandle: none in primitives/shadcn (scroll_area.rs:407, select.rs:250 in setup).
