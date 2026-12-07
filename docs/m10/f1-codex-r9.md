Codex r9 FAIL — 6 run PoCs + 1 private:
1 late doom: verdict decided before drain (engine.rs:1543); destructor during drain (1681-1685) first-touches Shared → Rerun; result dropped live (1551) → live write. PoC late_doom left 1 right 0.
2 Fork cell initializer copies Shared handle → stand-in captured before registration (151 vs 178); rollback restores contaminated snapshot; alias dead. PoC cached_stand_in.
3 ColdFrame::begin sets cold (1593) and enters pieces (1600) before guard (1607); panic in fresh_enter leaves forking() true forever. PoC failed_enter.
4 nested Shared init: due records completion order (139); live init after rollback reverses id order. PoC nested_order.
5 caught stand-in init panic: Rerun marked only after init returns (139-140); caught → Kept with fallback. PoC caught_stand_in_panic 0 vs 7.
6 nested failing init runs twice live (1725 catch + parent get_or_init 151). PoC nested_failure 2 vs 1.
7 WINDOW_OPTIONS mutable Shared: rerun writes speculative options into live cell (tooltip.rs:151/195, engine.rs:120). Existing test tooltip.rs:619 asserts the wrong outcome. PoC not run (private).
Nit: mailbox deliver doc says one batch per mailbox.
