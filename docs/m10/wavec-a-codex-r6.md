Codex r6 (scroll): FAIL 9
1. Systemic: pre-jump smooth sample: +30, jump 2000, +30 before compositor tick → predictor holds cumulative +60 with only the 2nd sample's stamp → 2060 not 2030. compositor/scroll.rs:749, tests.rs:1545 (helper ticks per sample, assertion accepts >2000).
2. Systemic: resampled mouse drag (HeldMoves) loses origin stamp: thumb move T1 held, wheel T2, flush at T3 → drag jump stamped T3 discards later wheel. window.rs:361,564, scroll.rs:860. Test bypasses HeldMoves.
3. Systemic: queued handler scroll_to(10) older than a program jump to 500 → put writes 10, next_generation promotes old cause to old+1 → newer jump loses. scroll.rs:110,394. Root: monotone revision used as causal stamp.
4. Systemic: native MayBegin and Began both map to WheelPhase::Began, each clears pending start → jump between them, moving Began after jump moves list. window.rs:981, mod.rs:1007.
5. Systemic: touchscreen pan: contact-down, jump, move past slop → first scroll step uses move stamp. interact.rs:919,3229,6295.
6. Architectural: native pairing false match within one window (queued zero-delta end vs current zero-delta begin). gui-display/src/scroll.rs:86.
7. Architectural: owed memory grows per notch during UI stall (deltas+steps vectors). compositor/scroll.rs:229,247; test counts compositions only (tests.rs:3056).
8. Architectural: held compositor-owned scroller: linear scans per sample on render thread (reachability, generation, target index) and on tick; 20k test exercises forwarded UI handler only. mod.rs:1099,1036, scroll.rs:780.
9. Systemic: clock::script(Duration::ZERO) after jump at 10 s → new stamps below handle generation → latch refuses. clock.rs:403, latch.rs:306.
Nit: speed estimation allocates a temp Vec per send (scroll.rs:653).
