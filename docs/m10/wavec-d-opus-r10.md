Opus clip r10 FAIL (2 PoCs run, release):
I1 (arch) repack trigger normalised by current root area (clip.rs:893-913, fits 880-883) → one far space hides scatter; warm miss 13 µs vs 131 ns cold (100x) at outlier x=-1e6. Fix: weight by viewport/query region or root area at pack.
I2 (arch) caret: ShownText::Field records shown text but not offset map (mode + composition) (paint.rs:843-850); place_caret maps via live InputMode (interact.rs:3722/3764, element.rs:547). Password→Text toggle: caret 9 vs 3. Fix: record offset map in ShownText::Field.
Plausible: P1 span matched by index into live spans (interact.rs:1891); P2 drag pointer vs resampled moves; P3 font fallback drift; P4 wakes not measured.
Nit: compose_alloc no assertion on texts; research §3 Box2D ratio is diagnostic only (box3d rebuilds every 8).
