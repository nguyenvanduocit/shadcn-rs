You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; wgpu 30, Metal on macOS), uncommitted working tree. Read AGENTS.md first.

READ-ONLY, except one repro file `crates/gui/tests/poc_gq_<you>.rs` (Claude may use `repro_`), deleted when done; for
crate-private repros give the in-module test in full and mark it "not run: needs private API". No other edits, no
git writes, no /tmp, filtered tests only. Prefix every cargo command with `SHADCN_RS_AGENT=GPU-QUICK`. Another
engineer (APPEND-ALLOC) edits crates/gui/src/clip.rs, paint.rs and layout/ at the same time; if the build breaks
briefly, wait and retry; failures there are not this task's.

EVIDENCE: an IMPORTANT finding needs file:line, a repro test in full, and its run output; otherwise PLAUSIBLE.

## Scope
Task GPU-QUICK (engine lane, paint): issues 992 (present copy clears instead of loading), 995 (layer textures
reused across effects through a spare pool), 994 (4×4 Bayer gradient dither). Brief + results:
docs/m10/gpu-quick-handoff.md (read it). Background: docs/research-2026-12-11-gpu-render-peers.md.
Files: crates/gui/src/gpu/{frame.rs, mod.rs, tests.rs, common.wgsl, shaders.wgsl, path_render.wgsl}.

## Look for
- **992**: is there any frame where the window texture's old pixels are still needed after the change (partial
  present, a blit smaller than the window, the overlay pass, a frame that presents without a blit, live resize per
  ADR-0049, a window larger than the canvas showing the background)? Show wrong pixels if so.
- **995**: a texture changing owner showing its last owner's pixels (class 8: is it cleared or fully overwritten
  before it is sampled?); the spare pool unbounded (class 13) or freeing a texture a frame still samples; the
  budget accounting (`Held.layers.bytes`) double-counting or missing spares; eviction order.
- **994**: determinism (replay, the cold check, pixel tests: same output every run); dither applied to anything
  that is not a multi-stop gradient (solid colours, text, images, masks); premultiplied alpha edge cases (alpha 0
  pixels getting colour; colour above alpha); interaction with the sRGB-encoded blending (ADR-0011).
- The generic-edge rule and no unsafe.

## Verdict
PASS or FAIL, then `[IMPORTANT|NIT|PLAUSIBLE] file:line — what — repro (run) — fix`. Out-of-scope: one line each.
