Codex clip r11 FAIL (4 public PoCs run; full code via get_agent_activity 9baae05c):
1 (systemic) click handler gets live bounds: refresh (app.rs:524), point mapped via frame (interact.rs:1873), event bounds from live node (2673) → click_half Some(false) vs Some(true).
2 (arch) presented cursor read requires live recipient: shown_node fails for removed child (interact.rs:1734/1831) → cursor Default before reading Hit::cursor (2195). removed_cursor Default vs Grab.
3 (arch) IME candidate rect from live caret/selection/metrics (window.rs:587, app.rs:398, interact.rs:3585/4124/4153) → moves before displayed caret. ime_anchor x 120.6 vs 0.
4 (systemic) hover changes before move callback (interact.rs:2258/2275); convergence key updated only on normal return (app.rs:445/508); guard (73) restores frame only → hover stuck after panic. hover_after_unwind.
Measured: first hit/frame over 20k translated spaces 200 µs median, 588 µs p95.
