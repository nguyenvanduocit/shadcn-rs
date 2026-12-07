# V3 fix round 1 (Codex Sol FAIL 5, Sonnet PASS with overlapping nits). Apply all; rules in /tmp/m10/rules.md.

Root cause of most findings: the test checks declarations against declarations; it must check the Rust producers and consumers that the GPU actually sees.

1. Uniforms are Rust types. Make Globals, TargetGlobals, PassParams and M4's page/gang uniforms `#[repr(C)]` bytemuck structs that the writers fill (frame.rs ~2399 hand-assembles 56 bytes today; m4.rs:373 binds 64 bytes). The test compares naga's struct size and member offsets with `size_of`/`offset_of!` of those types, and the bind/dispatch sizes come from `size_of` too. Then adding a field on one side fails.
2. Every consumer of a cross-checked constant is checked: m4_merge.wgsl's PARTIAL (and COLUMN) like the page pass (Codex: merge PARTIAL 24→20 stays green today).
3. Derived values are derived: TILE_FIX in path_compute.wgsl comes from TILE in the prelude; cap/join decode uses the generated CAP_SHIFT/JOIN_SHIFT and masks, not literals (`& 3u`, `ju(job, 16u)`, `0x100`). Check `F_STROKE` cannot overlap cap/join bits (test).
4. Capabilities: naga validation uses the capabilities the renderer actually requires; the renderer's adapter check requires the downlevel flag behind SHADER_FLOAT16_IN_FLOAT32 (or the shader stops needing it) — the test and device agree by construction. Fix the "every wgpu device" comment.
5. Binding tables reject duplicates (a Slot binding number appears once) — test.
6. One source for PCLIP_VEC4S (derive from clips::ENTRY). gpu/path/reference.rs's TILE uses path::TILE.
7. The constants test is not circular: keep constants_have_one_source, and extend it to catch literal encodings of owned constants where feasible; drop the self-confirming constant comparison or say plainly what it proves.
8. Stale comment shaders.wgsl:69 (gpu::module).
Out of scope, leave: other chunk kinds' shaders (record in report).

Each fix needs a test that fails without it (targeted revert with Edit). V3 is committed at f8ad924; your edits are on top. Other agents: layout/patch.rs + V2 test files (V2 finish). Checks: fmt own files, clippy gui -D warnings, cargo test -p gui --lib -- gpu:: chunk::, GUI_COLD_CHECK=1 same, bench.sh 0 SLOWER, verdict on 2-3 pages that draw paths/text. Report briefly.
