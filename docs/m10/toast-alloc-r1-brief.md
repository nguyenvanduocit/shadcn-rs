# TOAST-ALLOC round 1: brief (engine lane, cap 3)

Decision: D156 (performance-dx-lead). Issues: 71 and the TOAST-ALLOC row in `docs/issues.tsv`.

## Goal

Stress toasts "Burst 30" in release went from 2,132 allocations (the Nov 30 binary, before PORT-overlay) to 2,641 now. The ceiling is provisional at 2,678 (`crates/shadcn/examples/stress/scenes.rs`). Bring it back to **≤ 2,150** and set the ceiling there. Anything that must stay above 2,150 needs a separate budget decision that names the guarantee it buys. Ask me; don't decide it yourself.

## Known waste

From the DHAT table in the "issue 71" section of `docs/m10/k8-r1-report.md`, about 212 allocations:

| Site | Allocations | Waste |
|---|---|---|
| `reactive/trace.rs:23-24` | 89 | Signal names are formatted as text during a release burst. Make names lazy or `&'static`, or debug-only. |
| `geometry.rs:213` | 49 | Node ids are formatted for debugging on a hot path. |
| `svg.rs:57` | 45 | The toast's SVG icon is parsed again per toast. Parse it once and share it, for example through `Rc` or a static cache keyed by source. |
| `layout/engine/grid.rs` `fallback_layout` | 29 | Toast rows go through CSS grid. Check the sonner/toast markup: a typed row or column with `Lay` fits a toast. ADR-0027 says CSS only where an item needs it. |

Then attribute the rest of the ~490 by DHAT, site by site, and remove what has no guarantee behind it.

## Rules

- **Measure first.** Use a release DHAT profile on a quiet machine, with load below the CPU count. Check `uptime`, and if the machine is busy, wait; don't sleep-poll.
- **Report the counts.** For each site, give before and after counts.
- **Engine lane.**
  - Write a red test first: an allocation-count assertion for one toast in Burst 30, or a `-MEASURE` count in `tools/measures.txt`. It must fail at 2,641 and pass at the new ceiling.
  - Add a test for each failure class you touch: a shared parsed SVG across disposal, and trace names in debug versus release.
- **No behaviour change.** Run plain and with `GUI_COLD_CHECK=1`:
  - `cargo test -p shadcn --test overlay_measure`;
  - the sonner/toast scenario tests;
  - `score.py --measure`.
- **Visuals.** If the toast markup changes, run `crates/shadcn/verdict/run.sh sonner` and stay at or above the floor.

## Claims

These are yours:
- `crates/gui/src/reactive/trace.rs`, `crates/gui/src/geometry.rs`, `crates/gui/src/svg.rs`, `crates/gui/src/layout/engine/grid.rs`;
- `crates/shadcn/src/sonner.rs`, `crates/primitives/src/toast.rs`, `crates/shadcn/examples/stress/scenes.rs`;
- `docs/m10/toast-alloc-r1-report.md`.

SNAPSHOT-READ holds the other reactive files, `component.rs`, `control.rs` and `lib.rs`. Ask once, listing every path, if you need more.

Write `docs/m10/toast-alloc-r1-report.md`. Don't commit.
