# GPU-QUICK r2 verify (kept reviewers)

## Codex: FAIL on Q3 clock source only
- Q1 FIXED: common.wgsl:238 clamps to [0, alpha]; `gradient_keeps_zero_alpha_pixels_clear` ok.
- Q2 FIXED: `capture_bands` calls `trim_layers` after the draw returns, early `None` included (frame.rs:2479);
  `captures_bound_spare_bytes` ok.
- Q3: idle expiry works, rest frees only spare handles (wgpu keeps submitted resources alive), no busy wake loop.
  Finding: `step` passes `Instant::now()` (thread.rs:1461) to `rest`, not `gui::clock`.
- Q4 FIXED (frame.rs:2355). Q5 FIXED (frame.rs:3364, 3405).

## Claude: PASS
- Q3 FIXED: `compositor_state::thread::tests::spare_layer_textures_are_returned_once_the_thread_rests` (real render
  thread, woken by the spare's due time < 1 s) and `gpu::tests::spare_layer_textures_are_let_go_after_a_rest`;
  6/6 plain, 2/2 cold.
- Q5 FIXED by reading: ties on (used, effect), (used, effect, size), (used, effect id).
- Q1 FIXED: repro over alphas 0.1..7.9 levels, rect and path: 0 pixels with colour above alpha.
- rest(now): same clock as every other render-thread deadline; the render thread runs no app code; spare expiry
  changes only when memory is freed, no pixel or replayed value. No texture a pending frame samples is freed. One
  wake per due time.
- NITs: the thread test asserts slept < 1 s on a real clock (load flake risk, like issue 1009); a spare lives
  500 ms from first rest (deliberate).

## Orchestrator ruling on the Codex Q3 finding: no change
`let now = Instant::now()` at thread.rs:1461 predates GPU-QUICK; the render thread times every deadline on the OS
monotonic clock (thread.rs:981, 1004, 1346, 1557, ...). The `gui::clock` rule exists for replay determinism of app
code; the field replay clock reaches only app threads (85825175), and spare expiry changes no pixel, draw count or
logged value (`Held` is diagnostic feedback, not in the input log). Verdict: PASS.
