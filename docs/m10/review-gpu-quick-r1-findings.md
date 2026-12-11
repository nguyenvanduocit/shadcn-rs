# GPU-QUICK r1: merged findings (Codex FAIL, Claude PASS)

Q1 [IMPORTANT, Codex run repro; Claude NIT on the same cause] crates/gui/src/gpu/common.wgsl:231-237: the dither
   offset is added to premultiplied rgb without regard to alpha, so rgb can exceed alpha: a white gradient with alpha
   0.25/255 over transparent produced [1,1,1,0] at (0,3), breaking premultiplied RGBA. Fix: clamp each dithered
   channel to [0, c.a] (or scale the offset by c.a) before coverage. Codex's repro `gradient_keeps_zero_alpha_pixels_clear`
   (in docs/m10/review-gpu-quick-r1-codex.md) becomes a kept test.
Q2 [IMPORTANT, Codex run repro] crates/gui/src/gpu/frame.rs:2818: captures bypass the 64 MiB layer budget: resizing one
   effect moves each old texture into `spare_layers`, and only `end_frame()` evicts. Six standalone captures held
   72,810,496 bytes for one effect. Fix: enforce the shared layer budget when a capture finishes (including early
   returns after layer allocation), keeping the live frame's bookkeeping. Codex's `captures_bound_spare_bytes` becomes
   a kept test.
Q3 [NIT long-term, Claude run repro] frame.rs:3348-3360: spares age by frames drawn, so an idle app holds them forever
   (closed 1500×1100 overlay: +7,077,888 bytes on every later frame; before GPU-QUICK it was freed that frame).
   Fix: drop spares when the renderer goes idle (the render thread already stops its display link after 500 ms with
   nothing to draw), or age them by clock time; a test that idles after closing an overlay and sees the bytes return.
   Add the failure class Claude proposes ("an age counted in frames on a path that stops drawing") to
   docs/failure-classes.md with this as its example.
Q4 [NIT, Codex] frame.rs:2341 comment claims a full window of memory traffic per present: describe the guarantee (the
   pass may discard the old contents), leave the saving unquantified.
Q5 [NIT, Claude] frame.rs:3335-3339, 3368-3373: spare take/evict tie-break on `used` falls back to hash-map order;
   break ties deterministically (e.g. by size then id) so texture counts are reproducible.
