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
