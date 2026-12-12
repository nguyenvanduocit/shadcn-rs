# IMA-TRACE round 2 · Codex verification

- **FIXED — `review_derived_hit`.** Under `Precision::Broken`, the hit returned width 21 against cold width 84, and R3 flagged one mismatch. Under `Precision::On`, the engine ran the request, returned 84, and R3 flagged zero. In `typed_layout/ima.rs`, `inspect` compares each delivery with the cold answer to its raw request before checking whether the request ran.
- **FIXED — `review_observer_modes`.** The InherentSize and ContentSize requests both ran and produced `distinct=2 repeated=false fault=None`. Sending the original InherentSize request again produced `runs=[true, true, true]`, `repeated=true`, and a pass fault reporting “one run twice”.
- **Pass verdict verified.** In `trace.rs`, `Trace::observe` compares executed raw requests with `same_request`, which includes sizing mode. `Passes::judge` consumes that observed repeat flag. The retained D397 cell budgets use `BudgetQuestion::from_limits`. Neither computation calls the engine's `Key::of`.
- **Tracking verified.** IMA-INTRINSIC owns open issues #1111 for seed 1 (CSS row-wrap) and #1112 for seed 1000000 (CSS flow-root). Both scenarios require at most two distinct measures on each of the four schedules. [Task T-344](../../.kanban/tasks/T-344-ima-intrinsic.md)

I ran `SHADCN_RS_AGENT=IMA-TRACE cargo test -p gui --test poc_ima_codex_r2 review_ -- --nocapture --test-threads=1` on macOS. Both repros passed, and I removed the temporary test file.

PASS
