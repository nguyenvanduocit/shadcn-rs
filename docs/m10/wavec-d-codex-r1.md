Codex Astra r1 on wave C (d): FAIL, 6 IMPORTANT
1. arch: clip depth loses branch identity — effect output clip (left half, depth 1) and chunk clip (top half, depth 1) on different branches: content pass stops before the top clip → bottom-left quarter paints. Root: scene accepts independent effect/chunk clips; renderer assumes one ancestry path. gpu/clips.rs:209.
2. systemic: changing only the output clip (inner rounded → its parent) keeps stale layer texels (region equal), composite applies only parent → corners fill. Output-clip reverse index built only on full planning. frame.rs:1079, 807.
3. systemic: hit coverage omits clip transform scale (2× group transform, 0.30 device px inside two edges: shader 0.64, hit 0.42 → click rejected). clip.rs:235 vs common.wgsl:151.
4. arch: quad vs path/curve-text clips use different AA widths in a scaled layer (quad canvas scale 2, path recomputed relative to layer texture → 1); layer key uses target-relative map. shaders.wgsl:212, clips.rs:295.
5. systemic: ancestor-elision tolerance accumulates across a chain (1,000 coincident clips: elided 0.999 vs full 0.368). clip.rs:125, 148.
6. systemic: animating rounded parent still allocates per distinct child inside a filtered layer (fresh memo per layer-content rehash; key_in pushes onto fresh Vec). frame.rs:1256, clips.rs:317, 849. Test stops at ClipTree::update.
