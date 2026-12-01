# TOAST-ALLOC round 1: review brief (engine lane, cap 3; this round hunts)

## Read first

- D156 and D160 in `docs/decisions.tsv`;
- `docs/m10/toast-alloc-r1-brief.md`;
- `docs/m10/toast-alloc-r1-report.md`.

Diff only TOAST-ALLOC's claimed files:
- `gui/src/{reactive/trace.rs, geometry.rs, svg.rs, layout/engine/grid.rs, inspect.rs, icon.rs}`;
- `shadcn/src/sonner.rs`, `primitives/src/toast.rs`;
- `shadcn/examples/stress/{scenes.rs, main.rs}`.

Other tasks are editing other files at the same time.

## Check

1. **The savings are real.** Burst 30 went from 2,641 to 2,611. Check the per-site before and after counts against DHAT. Is the new ceiling of 2,650 a ratchet, at or below the measured count plus 1.5%?
2. **No behaviour change.**
   - Sonner and toast scenarios, plain and cold: stacking, overlap of in-flow toasts, limit, dismissal and announcements.
   - Trace and inspector output is still correct in debug.
3. **The shared caches** (SVG icon, trace names). Check them for safety across windows, disposal and replay (classes 17 and 23). No process-global state may leak between scenarios.
4. **The action-scoped DHAT harness.** It is opt-in, and costs nothing when off.
5. **The red test** fails at 2,641 and passes at the new value.

## Rules

- Source is read-only.
- PoC files are `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them with Write/Edit only, and delete them before replying.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`:
  - `cargo test -p shadcn --test overlay_measure`;
  - the toast tests in primitives.
- An IMPORTANT finding needs a code path and a repro that was run.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/toast-alloc-r1-codex.md`.
