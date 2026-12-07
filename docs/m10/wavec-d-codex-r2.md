Codex Astra r2 on wave C (d): FAIL 5
1. systemic: scaled layer retains stale edge texels: 2× fixture, move outer clip's left edge 21→20 — canvas elides outer at both, inner's canvas revision equal; its shape changes but replan iterates only clips.moved; canvas-relative memo accepts old revision. Invalidation omits an ancestor the layer actually draws. frame.rs:1142, clips.rs:474.
2. arch: hit testing accepts a pixel the scaled layer paints < half: (21,32) in that fixture, hit samples canvas clips at 21.5 → 1; GPU readback says < half. Hit path ignores layer rasterization/resampling. clip.rs:235, gpu/tests.rs:2909.
3. systemic: reparenting a clip's transform (under scaled layer → root): shape names same transform id; invalidator checks ancestry only after the move → old layer keeps texture. frame.rs:1145, 1164.
4. systemic: clip reparent via Changed.clips to a sibling branch bypasses check_output_clip (runs only when output clip id changes). frame.rs:1212.
5. systemic: 100,000× zoom: finite differences in coverage_at give zero derivative in f32 → interior unhittable. Shader uses transform coefficients. clip.rs:275.
Nits: min-over-frames hides per-row allocs (tests.rs:3125); reverse index retains historical pairs until whole plan (frame.rs:486); 64-bit shape hash as identity (clips.rs:474).
