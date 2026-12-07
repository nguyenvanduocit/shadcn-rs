Codex Astra r3 on wave C (a): FAIL 9 (source-traced, tests not run)
1. scroll.rs:306 — scroll_to(100) while UI handle says 100 but compositor shows 130 mid-fling: early return, no generation → explicit request doesn't return view to 100. (equal-offset early return still exists on handle path)
2. compositor/scroll.rs:597 — jump to 2,000, swipe 30 px before commit: predictor adopts new gen, but `committed` clears the 30 px applied + intent → single-step swipe lost. Test tests.rs:1495 encodes the bug (expects 2,000).
3. compositor/scroll.rs:446 — latch and predictor have independent gesture start times; predictor expires while fingers down, jump, move again before commit → replacement predictor dated from move; commit refuses latch but keeps predictor → moves jumped view.
4. interact.rs:2620 — UI route (Latched::Ui, wheel handler declines → UI latches enclosing list): jump mid-gesture, momentum still set_scroll's it; generation check only on Latched::Scroll.
5. compositor/latch.rs:102 — macOS: lift, jump, new flick within 100 ms inherits refused latch (swallowed); pointer moved before native momentum starts → momentum routed as new gesture. winit macOS view.rs:683 has native distinction before mapping to TouchPhase::Started — preserve it through input capture/replay.
6. compositor/thread.rs:647 — wheel timestamp f32 seconds vs jump µs; at 262,144 s uptime 31.25 ms resolution → swipe 5 ms after jump refused. Integer timestamps.
7. interact.rs:1765 / scroll.rs:520 — grant beats resampling: wheel counted via wheel_held, then next grant's displacement (wheeled=false) counted again in synced + on_wheel again → double notification.
8. layer.rs:369, 559 — read_layers on any non-empty log: owner_of walks all predecessors (50,000) + tab_after range scan → whole-frame cost back.
9. virtual_list.rs:1656 — each wheel notification allocates a 500 ms timer (≈60 queued at 120 Hz). One timer per list with latest deadline.
Nit: scroll_to_row_bottom double jump (virtual_list.rs:1185).
