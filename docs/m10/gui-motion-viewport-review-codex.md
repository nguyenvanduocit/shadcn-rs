# GUI-MOTION-VIEWPORT · Codex round 1

**Verdict — IMPORTANT. A visually resting transform can switch rasterizers on the deadline frame.** I reproduced the jump for two destinations in both plain and `GUI_COLD_CHECK=1` runs. The next UI commit and an independent cold mount agreed byte for byte.

| Outer destination | Projected deadline vs UI | Projected deadline vs cold mount | Max channel delta |
|---|---:|---:|---:|
| Scale 1.0000001, rotation 0° | 714 pixels | 714 pixels | 115 |
| Scale 1, rotation 360° | 718 pixels | 718 pixels | 115 |

**Code path.** The last projection keeps a matrix because the track turns. The first resting paint drops it because `Painted::is_identity` accepts a scale within 0.0001 of 1 and a whole turn. The GPU now filters its composed matrix by exact float equality. The one-step scale survives that filter, as does the sine residue produced by converting 360° to a matrix. Projection consequently draws the text and edges through the matrix route, while resting paint uses quads and atlas glyphs. [Compositor placement](../../crates/gui/src/compositor/mod.rs#L605) · [Resting placement](../../crates/gui/src/paint.rs#L2055) · [Identity predicate](../../crates/gui/src/style.rs#L1814) · [Matrix construction](../../crates/gui/src/scene.rs#L869) · [GPU filter](../../crates/gui/src/gpu/clips.rs#L65) · [Draw route](../../crates/gui/src/gpu/frame.rs#L729)

**Repro run.** In an 80 × 80 white scenario at DPR 1, place a black 60.5 px square at (8.49, 8.25) with radius 8 and scroll overflow. Give it a white 75.5 px child containing the text “Scrolling past edge”. Mount with outer scale 0.85 and child scale 0.95. Set a signal to start linear transform transitions to the table’s outer destination over 180 ms and child scale 1 over 120 ms. Check a tick at 120 ms, capture the previous commit projected at `motion_deadline()` (180000007 ns), then advance the UI to that same instant. Compare both captures with a fresh static mount of the destination. I ran `repro_viewport_codex::{residue,turn}` and removed the temporary source. The endpoint needs the same raster decision in projection and resting paint. Both destinations belong in the generated endpoint cases.

**Controls.** Exact unit scale at a nonzero pivot, signed zero, 2 px and 0.49 px translations, both nested retirement orders, and a reversal at 40 ms passed. The rounded enter fixture, retained-scrim exit check and four-seed presence generator passed plain and cold. I also compiled the generator against the current GUI sources with only the original committed GPU clip module substituted at compile time. Both modes then failed seed 17 at 149999999 ns on `previous-commit-ui`, confirming that the independent child zoom exercises the original defect. The changed classifier’s callers are confined to GPU drawing, layers and clipping. I inspected the existing Vega verdict artifacts for navigation-menu and all six carousel demos, each scoring 100.

## Round 2

**Verdict — PASS.** I reran the original clipped-text repros against both renderers. Each cell counts pixels where the deadline projection differed from the next UI commit at 180,000,007 ns. Comparison with an independent cold mount gave the same counts in every run.

| Destination | Round 1 plain | Round 1 cold | Round 2 plain | Round 2 cold | Finding |
|---|---:|---:|---:|---:|---|
| Scale 1.0000001 | 714 | 714 | 0 | 0 | FIXED |
| Rotation 360° | 718 | 718 | 0 | 0 | FIXED |

I traced the generator's actual draws. Seed 17 started at scale 1.0000001 and drew 360° for its first three retargets. Seed 997 started at 360°. All four seeds passed plain and with `GUI_COLD_CHECK=1`. With the round-one exact-matrix GPU filter retained and the three round-two identity changes reverted in the control build, the updated generator failed in both modes at seed 17, 149,999,999 ns, comparing projection with the next UI commit. I removed the temporary repro source after verification.
