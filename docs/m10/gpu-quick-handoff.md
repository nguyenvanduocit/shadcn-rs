# GPU-QUICK handoff (issues 992, 994, 995)

From the GPU peer research the user asked for (docs/research-2026-12-11-gpu-render-peers.md, rows 1, 5 and 7, and its
"Verification" section, which narrows each claim). Engine lane (paint), small. Paths: crates/gui/src/gpu/ only.
Do NOT touch crates/gui/src/paint.rs, layout/, interact.rs, compositor/ (TREE-GREEN-3 is under review there).

1. **992 present copy pass loads what it overwrites.** `crates/gui/src/gpu/frame.rs` ~2327 and ~3544-3547: the pass
   that copies the kept canvas to the drawable uses `LoadOp::Load`, then covers the whole drawable (~3592). When the
   copy covers the drawable fully (canvas and drawable the same size, no partial blit), use `LoadOp::Clear` (any
   colour) so the GPU need not read the old drawable; keep `Load` in any case where the copy does not cover it. Test:
   a pixel test that the presented/read-back frame is identical before/after on a few frames (incl. a frame after a
   resize where sizes differ), and a unit test of the load-op choice. Record, don't claim, any bandwidth/power number
   (the research verification says it is unmeasured).
2. **995 layer textures reused across effects.** Layer textures are pooled per effect, sized up in 128 px steps
   (`frame.rs` ~898, ~2787-2790). Reuse a free pooled texture of the same (rounded) size and format whoever owned it
   (Impeller's render_target_cache keys by description). Keep the existing lifetime (what the last two frames used).
   Test: open a popover, close, open a tooltip, close, open a dialog, close, then repeat the cycle — after the first
   cycle no frame creates a texture or bind group (`bind_groups_made` 0 / a texture-creation counter if one exists;
   add a cfg(test) counter if not). Pixel identity on the same frames.
3. **994 gradient dither.** No dither in crates/gui/src/gpu (ADR-0017 promised it). Add a deterministic ordered dither
   (4×4 Bayer, ±0.5/255 before quantising, keyed on the integer pixel position, as GPUI's shaders.wgsl 425-484) to
   gradient fills only (linear/radial/conic, OKLab mix). Deterministic, so replay and pixel tests stay stable.
   Tests: exact pixel test of a small gradient (values change by at most 1/255 and the pattern is the Bayer one);
   a banding check on a dark full-width gradient (count of distinct runs longer than N px drops). Verdict: run
   crates/shadcn/verdict/run.sh only on the demos with gradients you can find (`rg -l gradient crates/shadcn/src`),
   and report the score before/after; it must not drop below floor.

Rules: AGENTS.md (engine lane: failing test first; the generic-edge rule; no unsafe). One writer (you). Edit/Write only,
no git writes, no /tmp, SHADCN_RS_AGENT=GPU-QUICK, filtered tests only (plain and GUI_COLD_CHECK=1 where scenarios
are involved), never kill processes you did not start. End with a `contract-tests:` line (D375): name the gpu tests
whose pixels or counts this touches and their runs. Append results below, run `tools/check.sh <your paths>`, report, stop.

## Results (GPU-QUICK r1, 2026-12-11, on c6cd4534)

Peer rules adopted (from the research note, no new note): Impeller and Chromium clear a target they overwrite;
Impeller's render-target cache hands a texture to any request of the same description; GPUI's Bayer 4x4 dither
(`references/zed/crates/gpui_wgpu/src/shaders.wgsl:425-484`), at half its strength as this brief says.

- **992.** `frame.rs` `blit_pass` clears to the canvas's background at every size. The copy has no blend and
  covers the canvas's size, and the clear is what a larger window shows beyond it, so a load of the old drawable was
  never needed anywhere (the only remaining `Load` on the window texture is the overlay pass after a blit in the
  same frame, which must keep the blit). No bandwidth or power number is claimed: nothing was measured.
  Red→green: `the_present_copy_clears_the_window_texture_it_overwrites` (unit test of the load choice through a
  cfg(test) `blit_loads`). Pixel identity: `the_window_shows_the_canvas_pixel_for_pixel_with_the_copy_clearing`
  (3 changing frames, then resizes to larger, smaller and mixed sizes; each shown pixel equals the read-back canvas
  or the root's background). It passed before the change too: it guards the change, it was not red.
- **995.** A layer no effect drew this frame, or one outgrown by its own effect, becomes a `SpareLayer`; a layer
  that needs a texture takes a spare one of the same rounded size (the format is the renderer's, fixed), the most
  recently used first. Spare textures live under the layers' existing rules: dropped `LAYER_FRAMES` (120) frames
  after their last composite, and counted in `LAYER_BUDGET` (64 MB) with the layers, spare ones evicted first.
  "What the last two frames used" in the brief was read as the existing lifetime; a 2-frame one cannot pass the
  brief's own test (sizes differ, so the cycle reuses a texture 6 frames later). `Held.layers.count` stays "effects
  holding a layer" (`app::tests::group_layers_are_given_back_once_no_group_paints` keeps passing); spare bytes are
  added to `Held.layers.bytes`, as masks, reads and the canvas already are.
  Red→green: `layer_textures_are_reused_across_effects_of_the_same_size` (cycle 1 made 3 bind groups before,
  0 after; every frame's canvas equals a fresh renderer's). Generator: `seeded_overlays_make_only_the_layer_
  textures_a_frame_holds_at_once` (seed 995, 64 frames, 4 overlays in 3 size classes, two of one size at once,
  same-frame swaps) checks a cfg(test) `layer_textures_made` against an independent model (per class, the most
  of `last ∪ open`) and each canvas against a fresh renderer. Broken variants caught: no pool (counts 4 vs 3, 12 vs
  9), a spare of the wrong size taken (canvas differs from a fresh renderer's).
- **994.** `common.wgsl` `dithered`: the 4x4 Bayer threshold of the integer target pixel, `((t + 0.5)/16 - 0.5)/255`
  (at most 15/32 of a level), added to the premultiplied rgb before coverage. Applied to gradient fills only:
  `KIND_GRADIENT` and the text-through gradient with more than one stop (`shaders.wgsl`), and path gradients with more
  than one stop (`path_render.wgsl`); a one-stop gradient (a solid) and the layer mask gradient are not dithered.
  A level the gradient hits exactly stays as it is. Red→green: `a_gradient_is_dithered_by_the_bayer_matrix_on_the_
  pixel` (rect and path; a flat 20.5-level gradient shows 20/21 exactly as the literal Bayer matrix says) and
  `a_dark_wide_gradient_does_not_band` (rect and path; 0x20→0x30 and black→0x10 over 512 px: each pixel within a
  level of `Color::mix_oklab`, each 4x4 block within 0.2 level of the exact mean, no more than 2 equal blocks in a
  row; undithered there were 8). The dither-off variant fails both.
  Verdict (the only gradient demos: `rg -l gradient crates/shadcn/src` gives shimmer and chart; chart's grid uses
  one-stop gradients, so shimmer and marker, which holds MarkerShimmerDemo): `run.sh shimmer marker`, vega light,
  dither off 100/100 over 16 demos, dither on 100/100, no demo lower (compare.mjs).

Failure classes: 11 (referees independent: fresh renderer, literal Bayer matrix, CPU OKLab mix, read-back canvas;
broken variants shown above), 8 (a texture changing owner shows none of its last owner's pixels), 13 (the spare pool
is bounded by the frame and byte limits; the generator's model bounds what is made), 36 (the resize frames of the
992 pixel test), 12 (the cold check's capture draws through the same layer cache: all tests also run with
`GUI_COLD_CHECK=1`). Skipped: 1-7, 9-10, 14-35, 37-45, which cover reactive, structure, input, time and replay
contracts that this paint-only change does not touch.

Seen and filed, not fixed (failing without this change): `gpu::contract::tests::shaders_agree_with_rust` (read.wgsl's
`Step` has fields the Rust layout assertion lacks) and `gpu::tests::banded_curve_text_matches_the_full_scan_here`
(this Mac's adapter).

contract-tests: gpu::tests::{the_present_copy_clears_the_window_texture_it_overwrites,
the_window_shows_the_canvas_pixel_for_pixel_with_the_copy_clearing, layer_textures_are_reused_across_effects_of_the_same_size,
seeded_overlays_make_only_the_layer_textures_a_frame_holds_at_once, a_gradient_is_dithered_by_the_bayer_matrix_on_the_pixel,
a_dark_wide_gradient_does_not_band, a_resized_window_shows_the_last_frame_in_its_corner_over_the_roots_background,
a_window_dragged_larger_is_configured_once_and_presents_before_the_ui_commits, an_overlay_over_a_resized_window_stays_with_the_frame_in_its_corner,
a_frame_that_changes_nothing_presents_nothing_though_it_holds_a_texture, a_fade_is_folded_unless_what_it_holds_overlaps}
+ app::tests::group_layers_are_given_back_once_no_group_paints 12/12 plain and cold; gpu:: 144/146 plain and cold
(the 2 filed above); decoration gradient tests 2/2 plain and cold; verdict shimmer+marker 100 → 100.

## Results r2 (review r1 findings Q1-Q5, docs/m10/review-gpu-quick-r1-findings.md)

- **Q1** `common.wgsl` `dithered` clamps each channel to `[0, alpha]`. Kept test `gradient_keeps_zero_alpha_pixels_clear`
  (Codex's repro): red before (`[1, 1, 1, 0]` at (0, 1)), green after.
- **Q2** `capture_bands` now wraps the drawing (`capture_bands_drawn`) and calls `trim_layers` (the frame-age and
  64 MiB budget half of `end_layers`, split out) however the capture ends, early returns included; the frame's own
  bookkeeping (spares from effects not drawn, transient slots) stays at the frame's end. Kept test
  `captures_bound_spare_bytes`: red before (72,810,496 bytes), green after.
- **Q3** `GpuRenderer::rest(now)` ages spare textures by the clock while the render thread sleeps: a spare is
  stamped when the renderer first rests with it and let go `SPARE_REST` (500 ms, as long as the display's ticks run
  on with nothing to draw, `gui_display::IDLE`) later; it returns the next due instant, which the thread adds to
  what it sleeps until (one wake). Frames drawn meanwhile do not restart it; a texture taken and let go again starts
  anew. The call is one line in the asleep branch of `compositor/thread.rs` `step` (claimed for this:
  the renderer cannot see its thread go idle from `gpu/`). Tests: `compositor_state::thread::tests::spare_layer_
  textures_are_returned_once_the_thread_rests` (a real render thread: close an overlay, rest; red before, bytes
  524,288 vs 262,144 after 2 s; green after, woken by the spare's time in about 0.5 s) and `gpu::tests::spare_
  layer_textures_are_let_go_after_a_rest` (explicit instants: due, kept, taken by an overlay of its size, let go,
  no wake left). Failure class 46 "An age counted in frames on a path that stops drawing" added to
  docs/failure-classes.md with Q3 and Q2 as its example.
- **Q4** the blit comment states the guarantee (the old contents may be discarded) and that the saving is not measured.
- **Q5** spares carry their last effect: take breaks ties on (frame used, effect), eviction on (frame used, effect,
  size), live-layer eviction on (frame used, effect id); nothing is left to storage or hash order.

Verdict shimmer+marker after Q1: 100/100, no demo lower. Filed (minor, engineering-manager): two render-thread timing
tests (`wayland_callbacks_a_present_answers_at_once_set_the_refresh`, `moved_to_120_hz_...`) fail now and then at
load 6.9 on 10 CPUs and pass on rerun and cold; the new `rest` call is a no-op there (no spares).

contract-tests r2: gpu::tests::{captures_bound_spare_bytes, gradient_keeps_zero_alpha_pixels_clear,
spare_layer_textures_are_let_go_after_a_rest, the r1 six} + compositor_state::thread::tests::spare_layer_textures_are_
returned_once_the_thread_rests + app::tests::group_layers_are_given_back_once_no_group_paints 11/11 plain and cold;
gpu:: + compositor_state::thread::tests 189/193 plain (2 filed in r1, 2 timing flakes filed above), 191/193 cold.
