# CANVAS-TOPMOST r1 review findings

## Claude (sonnet) — FAIL, 1 IMPORTANT
- C1 class 13, systemic: after removals a hit costs O(removed). World::remove (mod.rs ~1781) adds nothing to `fresh`,
  `restructured` keeps `retop = reranked || fresh.len() > FOLD` false; Descending::next_over (aabb.rs) returns dead
  leaves with their old high rank; topmost `base.object(i)` is None → continue. Repro: 20,000 stacked rects, fold,
  remove ids[1..] → candidates 40 → 40,002. Fixed only after 513+ other edits fold.
- NITs: raise in 1M debug = 164 ms (tops 114 ms; rerank was already O(n)); `along` px*dy - py*dx overflows above
  ~1e154 (stroke at 1.5e160 missed; ±1e200 stroke missed, fill under it returned) — normalise before the cross
  product; zero-length square cap treated as a disc; per-hit allocations (BinaryHeap + two Vecs).

## Codex (gpt-6.2-sol high, paseo 3f5284e4) — FAIL, 4 IMPORTANT, all reproduced
1. = C1. Repro (unit test in canvas/tests.rs):
   ```rust
   let w = world();
   let ids = w.extend((0..8192).map(|_| (WorldPath::rect(0.0, 0.0, 10.0, 10.0), black())));
   let cost = || { let b = super::candidates(); let h = w.hit((5.0, 5.0), 0.0); (h, super::candidates() - b) };
   let (_, initial) = cost();
   for id in &ids[4096..] { w.remove(*id); }
   let (hit, after) = cost();
   assert_eq!(hit, Some(ids[4095]));
   assert!(after <= 52);   // got 8218 (initial 28)
   ```
2. class 26, systemic: a collinear curve that doubles back paints where it cannot be picked. Flatness test measures
   control-point distance to the infinite chord line (mod.rs ~598; quad conversion ~379; hit shape ~789), so
   quad_to(100,0 → 10,0) from (0,0) collapses to the 0..10 segment; GPU inks (52.5, 0), hit returns None.
   ```rust
   let id = w.add(WorldPath::new().move_to(0.0, 0.0).quad_to(100.0, 0.0, 10.0, 0.0),
                  PathStyle::stroke(Gradient::Solid(Color::BLACK), Stroke::round(2.0)));
   let shot = shoot(&mut gpu(), WorldView { key: 1, bounds: Bounds { x: 0.0, y: 0.0, width: 100.0, height: 100.0 },
       world: w.snapshot(), camera: Camera::default().center((52.0, -0.5)), tiled: false }, (100, 100));
   assert_eq!(shot.pixel(50, 50).map(|c| c[0]), Some(0));   // passes: GPU inks it
   assert_eq!(w.hit((52.5, 0.0), 0.0), Some(id));           // fails: None
   ```
3. class 26, architectural: the bbox excludes painted corners of diagonal square caps. Placement pads the path box by
   half the stroke width (mod.rs ~1566); a rotated square cap reaches hw·√2 on a world axis; fresh filter (~1432) and
   placed filter (~1144) reject points `takes` accepts; painted cap path_compute.wgsl:533.
   ```rust
   let id = w.add(WorldPath::new().move_to(0.0, 0.0).line_to(100.0, 100.0),
                  PathStyle::stroke(Gradient::Solid(Color::BLACK), Stroke::new(20.0).cap(Cap::Square)));
   let at = (-12.0, 0.0);
   assert!(w.snapshot().object(id.0).unwrap().as_path().unwrap().takes(at, 0.0)); // passes
   assert_eq!(w.hit(at, 0.0), Some(id));                                          // fails: None
   ```
4. class 26, minor: zero-length square cap picked as a disc (mod.rs ~912); renderer paints a square (gpu/path.rs:116,
   path_compute.wgsl:497). `move_to(50,50).line_to(50,50)`, width 20, Cap::Square: hit (58,58) → None.
- NIT: warm hit makes 6–7 allocations. Probes passed: lift/move nesting, pick panic recovery, pick call order,
  live/held/cold agreement, fill rules, zero/negative widths, non-finite inputs, 1e16 translation.
- Noted: the seeded referee shares `takes`, so shape defects 2–4 pass it.

## Merge (orchestrator)
Shared: C1 = Codex 1 (IMPORTANT). Codex 2, 3: IMPORTANT, reproduced, kept. Codex 4 = Claude nit: in scope (class 26,
painted shape), minor, fix. Overflow nit: fix (cheap). Allocation nit: filed only if the fix round does not remove it.
Root cause of 2–4: the hit narrow phase derives its own geometry (flattening, caps, bounds padding) instead of the
geometry the GPU paints; and the referee shares that same code, so it cannot see the divergence.
