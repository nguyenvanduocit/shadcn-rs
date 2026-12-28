**Finding 3 — FIXED.** `crates/shadcn/src/dialog.rs:460` now uses a `0.01` tolerance, covering the reported 0.5-pixel overflow.

Regression coverage at `crates/shadcn/tests/modal_footer.rs:270` includes 0.25 and 0.5 logical pixels at 1×, 1.5× and 2× scale.

No new findings introduced by this fix. Read-only verification, no builds or tests run.