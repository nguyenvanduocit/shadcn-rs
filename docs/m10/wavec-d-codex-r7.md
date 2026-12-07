Codex r7 (clip tree): FAIL 5
1. Systemic: idle reads shown frame and next deadline with separate clock samples (app.rs:1352, window.rs:270) → B shown between reads, deadline skips B, UI sleeps with A hovered. One timestamp for frame+successor.
2. Systemic: input_shown marks B checked before dispatch (app.rs:387,457); a modifier event stamped B updates no hover → idle sees B checked → A stays hovered. Marker must mean last actual hover evaluation.
3. Systemic: Gone move discards new coordinates (app.rs:394, interact.rs:2145) → convergence hit-tests old position. Keep physical position for current-frame hover.
4. Systemic: event-coordinate mapping falls back to live node's static transform (interact.rs:1231,2572); A-frame click on a paragraph scaled in B tested against wrong span (same node identity). Map in the shown frame's transforms.
5. Architectural: hit composes one chain per transform space (20k transformed controls → 20k chains on a miss, clip.rs:345); 20k full-width rows overflow into one `wide` list (clip.rs:519) → linear; counter misses candidate visits (interact.rs:5416).
Nits: retention test bypasses UI notifications and Weak probes defeat reuse (tests.rs:1140, compose.rs:480); 60 MB estimate lacks display-rate evidence for first 250 ms at 240 Hz (compose_alloc.rs:154, ADR-0015:451).
