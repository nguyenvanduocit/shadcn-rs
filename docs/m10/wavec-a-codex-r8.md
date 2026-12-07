Codex r8 (scroll redesign ADR-0032): FAIL 6
1. Arch: frame grant publishes a watermark without closing its run: wheel 1, grant through 1, wheel 2 before take → same open run, live UI takes neither (applied==2); headless grant takes both (through=u64::MAX). thread.rs:866, outbox.rs:230, mod.rs:1719; slice asserts only final settle (tests.rs:3652).
2. Arch: wheel routed through a UI handler (renderer enqueues callback) vs click from platform: independent enqueues; click takes empty outbox, jumps Top, fallback wheel scrolls away. window.rs:667, thread.rs:669, window.rs:559. Root: two producers into UI input, cut orders only compositor displacement.
3. Arch: input log can't reproduce live outcome: wheel +40, click Top ends 0 or 40 depending on render schedule; recorder saves only platform events; replay dispatches wheel synchronously. ADR-0032:100, input_log.rs:853, replay.rs:235.
4. Systemic: range shrink reclassifies surviving synthetic fling as real (scroll.rs:771) → survives the jump's generation check (interact.rs:1855). Provenance lost when clamping.
5. Systemic: prediction recorded before edge clamp (scroll.rs:143, 598, 410) → settle correction moves content back from the edge (100 → 95).
6. Arch: commit work O(N²) in moved containers (ids.contains, linear run lookup) under outbox mutex (scroll.rs:721, outbox.rs:111).
Nit: ADR abort text should qualify main_frame_applied_deltas (cc property_tree.cc:2282).
