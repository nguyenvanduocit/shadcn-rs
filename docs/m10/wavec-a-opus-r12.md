# Scroll Opus r12 — FAIL 1 (PoC run 4/4)
I1 (architectural): latch one-way. divert hands latch to UI (thread.rs:597-612) but compositor keeps pre-panic latch via take_accepted/after (737-738, mod.rs:1389-1410); while diverted G1 Ended + G2 Began go to UI; restore (924-937) hands nothing back; G2 Changed through compositor matches stale latch (Fingers) → scrolls inner. [10,30] vs [20,20]. Fix: latch round-trips (UI latch handed back on restore; compositor's dropped when divert handed it).
P1 ensure_device retries forever 100ms + eprintln, no backoff, even hidden. P2 held trackpad steps/fling not advanced while device lost (hidden skips frame). P3 visit set vs fading thumbs.
Out: ToUi::Mail outside the one producer, unlogged (replay of cross-thread mail).
