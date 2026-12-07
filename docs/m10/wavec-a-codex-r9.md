Codex scroll r9 FAIL:
I1 (systemic, PoC run): replacement scroller at same key/owner takes previous scroller's wheel: outbox take discards instance id (outbox.rs:306), UI finds by key+owner (interact.rs:1886/1908). PoC remounted_list_does_not_take_previous_lists_wheel → (40,40) vs (0,0).
I2 (architectural, PoC run, measured): commit scans every run per id (scroll.rs:768/774/795/822) → quadratic in sparse cuts: 256 entries in 256 runs 12,812us vs one run 201us (debug).
I3 (systemic, private PoC): replay assumes one raw UI event per input take; live window coalesces held-pointer moves (window.rs:620/475) → replay spends release's take on a raw move (replay.rs:1327/1333); Top release left queued, 40 vs 0.
NIT: ADR-0032 :143 describes waiting for cut ack as future remedy though I1 already requires Through(w).
