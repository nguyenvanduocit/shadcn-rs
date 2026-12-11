# How peers render on the GPU, and where they beat us (2026-12-11)

Asked by the user (2026-12-11): "how do other projects solve GPU rendering, and is any better than us; dig deeper".
Three branch notes hold the evidence with file:line citations into `references/` and our code:

- A, the frame's way to the display (present, pacing, damage, latency, power): [docs/m10/research-gpu-peers-A-present.md](m10/research-gpu-peers-A-present.md)
- B, GPU work per frame (batching, order, overdraw, uploads, layers, effects): [docs/m10/research-gpu-peers-B-gpuwork.md](m10/research-gpu-peers-B-gpuwork.md)
- C, the pixels (text, vector paths, colour, HDR): [docs/m10/research-gpu-peers-C-pixels.md](m10/research-gpu-peers-C-pixels.md)

Peers read: GPUI (Zed), Chromium (cc/viz), Skia Graphite, WebRender, Flutter Impeller, vello, Makepad, HarfBuzz hb-gpu,
wgpu's Metal backend. Nothing was built or measured for this note: every gain is an estimate that GPU-PEER-BENCH settles.
Missing from `references/` (claims resting on them are marked in A and C): Chromium's macOS layer-tree and display-link
code and `ui/gfx`, Flutter's darwin shell, Firefox's per-tile Core Animation layers, most of Skia outside `src/gpu`.

## Verification (independent Codex fact-check, 2026-12-11)

The cited code was re-read; these claims were narrowed (the table below already reflects them):
- **Row 1**: the copy pass does `Load` and then overwrite the whole drawable, but "one full-window memory read saved
  per present" is an estimate: 8/59 MB are surface sizes, not measured traffic (wgpu also tracks init for `Load`,
  `references/wgpu/wgpu-core/src/command/render.rs:1160`). Measure before claiming a saving.
- **Row 2**: a scroll damages each moved chunk's old and new clipped bounds (`frame.rs:1670, 1848, 1882`): a dense list
  covers the viewport, a sparse scroller does not. "Always the whole viewport" was too strong.
- **Row 3**: a full-window scrim fade can damage the whole window, but the redraw skips hidden entries and can
  composite an unchanged cached layer without re-rasterising its children (`frame.rs:2141, 2749`). The cost is
  smaller than "every page chunk drawn again"; measure it.
- **Row 6**: ScreenCaptureKit measures input → first changed pixel in the compositor's capture, not photons; light
  needs photodiode calibration (`docs/research-2026-11-23-frontiers.md:175-184`).
- **Row 7**: layer sizes round up in 128 px steps (`frame.rs:898`), so a growing effect can reuse its texture; the gap
  is reuse *across* effects. Impeller's cache also expires entries, so it does not guarantee zero allocations.
- **Row 8**: the occlusion skip takes the last root-state chunk whose first opaque rect covers each damage rect
  (`frame.rs:2141, 4018`), not only the window background. The gap is narrower: non-root and partial occluders.
- **Row 9**: wide gamut is bigger than a surface flag: `Oklch` → paint `Color` already clamps to sRGB
  (`crates/gui/src/color.rs:64, 453`), so a P3 surface needs a wider colour type through paint, not a blit matrix.
- **Row 10**: GPUI packs images ≤ 512 px but spills to other pages; one draw needs one compatible batch on one page.
- **"No present when nothing is damaged"** holds for an up-to-date idle window; a stale window still blits, and
  pending world-tile jobs can submit GPU work with empty damage (`frame.rs:2205`).
- **"At the draw floor"** is the canvas pass of the measured pages (e.g. `alert`: 9 draws overall, 1 canvas draw at
  floor 1; `docs/m10/draw-batch-count-handoff.md:77`).
- **"Exact-area beats MSAA on thin features"** holds except ADR-0031's documented counterexamples (two disjoint
  opposite quarter-pixel strips give 0 instead of ~50%).
- Unverifiable here (source not in `references/`): Chrome keeping the page as its own macOS surface during a scroll
  or fade; upstream Skia/Chromium text-gamma parity (our port exists; the upstream files are missing).

## Where we already match or lead

- **Steady frames cost nothing**: damage-only redraw into a kept canvas, no present when nothing is damaged, render
  thread asleep and display link stopped after 500 ms idle. GPUI redraws its whole window on every frame it draws.
- **Batching**: shadcn pages draw in 1–10 draws, at the proven floor (DRAW-BATCH-MEASURE, d90aa99f); all glyph atlas
  pages behind one binding (GPUI binds per page); instances kept on the GPU, 0 B uploaded on a steady frame, 36 B on a
  hover (GPUI re-uploads its scene every frame).
- **Anti-aliasing**: analytic per pixel, one sample (as GPUI); exact-area path coverage beats stencil-then-cover/MSAA
  (Impeller, Skia tessellation) on thin strokes; Skia itself sends small paths to a CPU atlas for quality.
- **Group opacity** is exact where children overlap (GPUI multiplies always, wrong on overlap).
- **Text** matches Chrome's model: Skia's mask gamma table, Chrome's LCD rules, Slug (hb-gpu) for transformed text,
  4 subpixel bins, vertical-only hinting where Chrome hints.

## Where a peer is better: the merged ranking

Ranked by expected user-visible gain per cost, on macOS (D302). Size: S ≤ ½ day, M ≈ 1–2 days, L ≥ 3 days.

| # | Gap | Peer that does it | Gain | Size | What settles it |
|---|---|---|---|---|---|
| 1 | The present copy pass **loads** the drawable's old pixels it then overwrites (A §gap 1; `frame.rs:2327, 3544-3547`) | every Metal peer clears or don't-cares | one full-window memory read per present removed (8 MB at 1080p, 59 MB at 5K); biggest on small changes (caret, hover, spinner) | S | GPU power for a blinking caret, Load vs Clear; a pixel test that the copy still covers the window |
| 2 | **A scroll redraws the whole scroller viewport** (B #1; `frame.rs:1848-1873`) | WebRender tiles in scroll space; Chrome per-quad CA layers | GPU fill per scroll frame from the viewport to the exposed strip; energy at 120 Hz on 1M-row lists and charts | M (shift the region, redraw the strip; the scroll is already floored to a device pixel, D257/D266), L for tiles | damage px, GPU time and power during a 1M-row fling, vs GPUI |
| 3 | **A fade over an unchanged page redraws the page every frame** (B #2; dialog/sheet backdrops) | Chrome keeps the page as its own surface | no page redraw while a dialog/sheet/drawer animates; input-to-photon on heavy pages | L (a second kept surface; shares a mechanism with #2's tiles) | damage, draws, GPU time per frame of a dialog over a 1k-row table and a 1M-point chart |
| 4 | **Light-on-dark text unmeasured; dilation ignores text colour** (C #1; `text/raster.rs:625`, sample is black on white) | GPUI picks 5 dilation levels from text luminance | dark mode is half of shadcn | S to measure (rows in `text-sample.tsv`), S–M to fix | ink ratio outside 0.95–1.05 vs Chrome on white-on-dark |
| 5 | **Gradients are not dithered** (C #2; ADR-0017 promised blue noise, not built) | GPUI Bayer 4×4 ±1/255; Chromium paint dither | no banding on dark/large gradients | S (ordered dither keyed on position: deterministic, replay-safe) | banding metric vs a Chrome screenshot of the same gradient |
| 6 | **No input-to-photon number on screen** (A gap 2) | Zed measures key → first changed pixel with ScreenCaptureKit | the latency goal gets a real number; decides 2 vs 3 drawables, CAMetalDisplayLink | M (capture harness, quiet machine) | the measurement itself — fold into GPU-PEER-BENCH |
| 7 | **Layer textures reused only by the same effect at the same size** (B #3) | Impeller reuses by texture description | no texture/bind-group creation on popover/tooltip/dialog open | S | `bind_groups_made` and CPU time per open/close |
| 8 | **Overdraw: hidden pixels skipped only under the root background** (B #4) | WebRender occluders; GPUI opaque pass with depth | fewer hidden pixels on full redraws | S for occluder skip; M–L for a depth pass | a drawn-area counter (overdraw factor; build (a) if > ~2.5) |
| 9 | **Wide gamut**: we pass `Auto` → sRGB (C #4; `gpu/mod.rs:1099`), and `Oklch` → `Color` clamps to sRGB first (`color.rs:64, 453`) | wgpu 30 offers DisplayP3 on Bgra8Unorm; Flutter tags colours with a space | OKLCH theme tokens outside sRGB shown as authored | L (a wider colour type through paint plus a P3 surface; needs a product call) | an out-of-sRGB OKLCH demo where Chrome is wider than us |
| 10 | **One draw per image** (B #5) | GPUI packs ≤ 512 px images into an atlas | N images → 1 draw (CPU encode) | S–M | draws and encode time on a 50-row avatar list |
| 11 | **Throttle in Low Power Mode, heat, inactive windows** (A gap 5) | GPUI | energy for background animation | S, needs a product-manager ruling | presents/s and GPU power, gui vs GPUI |
| 12 | **Drawable acquire may block without limit** (A gap 7: wgpu disables Metal's timeout; ADR-0015 assumes 1 s; first frame may wait the 1 s retry) | — (a correctness check) | no hang on sleep/wake, display unplug, minimise; faster first frame | S live check, fix only if it fails | longest drawable wait over that session; launch → first frame |
| 13 | **ADR-0031 path coverage defects** (C #3) | none solves them exactly | correctness on rare path shapes | L, engine lane | ADR-0031 fixtures as failing GPU tests |
| 14 | Copy only the damage to the display / own IOSurface pool (A gap 3) | Flutter (≤ 0.7 damage), Chromium per-buffer damage | present cost ∝ damage | L, new unsafe in gui-display (ADR-0029) | only if after #1 the copy is ≥ half the GPU time/power on small changes |
| 15 | Reuse rendered pixels when scrolling via OS layers (A gap 4) | Chrome, WebRender native compositor | scroll power | very L, engine ADR replacing the single canvas | gui scroll GPU power > Chrome's by 20% after #2 |

Parked with a reason (each note has the detail): draw reordering (D341 stands: only synthetic pages exceed 2×;
revisit on a zoomed canvas with text labels), writing straight into mapped memory (steady frames upload 0 B), sharing
one blurred backdrop between sibling panels (no shadcn demo has two), HDR/EDR (no peer UI toolkit ships it; needs a
product decision, the release standard has no HDR row), ProMotion keep-alive after input (no 120 Hz panel on this
Mac), CAMetalDisplayLink (Zed measured it slower: zed#66954, 44.6 vs 27 ms median), Zed's gamma formula, Makepad's
SDF text atlas, stencil-then-cover/MSAA paths, vello compute as a renderer (ADR-0017).

## GPU-PEER-BENCH: what it measures (scope for the task)

- Report every scene in two regimes: the natural frame (damage only) and a forced full redraw — GPUI always redraws
  the whole window, so one regime alone misleads.
- Counters to add first (measure only): drawn area (overdraw factor), texture creations per frame.
- GPUI's side: draws = batches from its public `scene.batches()` + 1 opaque pass; GPU time from its timestamp queries.
- Power: `powermetrics --samplers gpu_power`. Input-to-photon: key event → first changed pixel (ScreenCaptureKit).
- Scenes: 1M-row fling; 1M-point chart pan; a dialog opening and closing over a 1k-row table; a 50-row avatar list;
  a mixed page (cards, icons, text, chart); a zoomed canvas with text labels; a window resize; a blinking caret.

## Proposed next steps (for the owning roles)

- performance-dx-lead + engineering-manager: run #1 (S), #5 (S), #7 (S), #12 (S, live check) as small engine tasks;
  #4 measurement first (S). Decide GPU-PEER-BENCH's harness shape before #2, #3, #8, #14.
- architect: #2 (scroll shift) and #3 (kept page surface) need one design that shares the mechanism; an ADR amending
  ADR-0016 after the bench.
- product-manager: #9 wide gamut and #11 throttling are product calls; HDR stays parked.
