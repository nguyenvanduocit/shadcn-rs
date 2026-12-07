Codex r7 (scroll): FAIL 9
1. Systemic: handler scroll_to(10), (20), (30) same stamp T: 2nd promotes register to T+1, 3rd rejected → 20. scroll.rs:124. Root: write order within a handler encoded by changing cause stamp.
2. Systemic: virtual list stale jump: jump_to changes anchor + pending request before keep_at checks stamp; rejected jump still moves rows. virtual_list.rs:1491,1657.
3. Architectural: owed compaction: 65 +1 notches, jump stamped between first two → merged pair takes 2nd stamp → 565 not 564; long stall merges arbitrarily large prefix. compositor/scroll.rs:100,397.
4. Architectural: compaction breaks clamping when range changes (−10,+10, then ±1 alternating; max 100→200 → 1 vs 11). compositor/scroll.rs:214.
5. Systemic: Changed(+30), end, MayBegin before tick: displacement only in predictor; stop_gesture_unless(None) drops it → A unmoved. mod.rs:1149, compositor/scroll.rs:898, tests.rs:1608 (swipe helper ticks every event).
6. Architectural: native key gets delivery time (~100 ms) while tapped wheel gets OS time (20 ms) → key's jump suppresses physically later wheel. window.rs:1367, macos.rs:838. Mixed time sources.
7. Systemic: Scenario::measuring resets LOGICAL to 0 while live handles keep generations → new input loses. app.rs:1562, clock.rs:427.
8. Systemic: script(0) after jump at 10 s: folded stamp ~10 s vs physical reset → scrollbar idle duration negative → thumb visible ~10 s extra. app.rs:1904, compositor/scroll.rs:687,741. Folded HLC read as duration.
9. Architectural: every main-frame grant `send` scans all 20k scrollers. compositor/scroll.rs:987; test counts indexed reads only (tests.rs:3222).
Nit: input_nanos fabricates a stamp in release when cause context missing (scroll.rs:144).
