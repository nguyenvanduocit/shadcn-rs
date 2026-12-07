You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library on wgpu; crates gui ← primitives ← shadcn), uncommitted working tree on branch m10-style.

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Disk is tight, so build only what you need. Other agents are editing right now: crates/gui-display/ (a new crate, mid-creation — if cargo says its manifest is broken, wait a few minutes and retry), crates/gui/src/{clock,window,app}.rs, crates/gui/src/value*, interact.rs, layout/*, list/*, and V2's cold-check test files. Failures there are not this round's.

SCOPE. Task V3 (plan docs/plan-2026-11-21.md row V3): a #[test] that runs naga on the real assembled shaders (with and without dual-source, gang 1..=16) and checks constants, uniform sizes and bindings against the Rust side; KIND_*/F_* constants single-source, generated from Rust. Acceptance: the test fails when one constant drifts. Rank IMPORTANT only real bugs (including any rendering behaviour change introduced by the refactor) or real gaps in what the test proves, inside that scope. Out-of-scope problems: OUT-OF-SCOPE, one line each. Minor: NIT. Verdict PASS when there are no IMPORTANT findings.

CLASS. Tag every finding systemic / architectural / long-term / minor; for systemic or architectural, name the root cause in one line.

Review V3 round 2 (fix round after round 1; V3 base committed at f8ad924, fixes uncommitted on top — review `git diff` of the V3 files). Round-1 decisions given to the agent: /tmp/m10/v3-fix-r1.md (items 1–8); check each was applied correctly and introduced no rendering change or new bug. Files (plus crates/gui/src/gpu/clips.rs, gpu/path/reference.rs, m4 wgsl files if touched — see git diff): crates/gui/Cargo.toml (naga dev-dep), Cargo.lock; crates/gui/src/gpu/{contract.rs (new), contract/reflect.rs (new), contract/tests.rs (new), mod.rs, path.rs, frame.rs, read.rs, common.wgsl, shaders.wgsl, path_render.wgsl, path_compute.wgsl, slug.wgsl}; crates/gui/src/chunk/runtime.rs; crates/gui/src/chunk/kinds/m4.rs. Note gpu/mod.rs, frame.rs had a committed frame-timing change in 269f8cd/b5c50f4; only the uncommitted diff is V3's.

Round-1 fix claims: uniforms are #[repr(C)] bytemuck structs (Globals, TargetGlobals, PassParams, Step, M4Params, PageP, GangP) filled by the writers, sizes from size_of; assert_layout! compares naga size/member offsets with size_of/offset_of!; PARTIAL/COLUMN generated for all M4 passes from one pass_specs(gang); TILE_FIX derived from TILE*FIX; cap/join masks, JOB_FLAGS, head layout generated; renderer REQUIRED_DOWNLEVEL includes SHADER_F16_IN_F32 and test validates via wgpu_naga_bridge::create_validator with the same values; duplicate-binding test; clips::ENTRY_VEC4S single source; constants test scans decode lines for literal shifts/masks; bytemuck derive feature + wgpu-naga-bridge =30.0.2 dev-dep. Admitted: other chunk kinds uncovered; other job word indices still literals; curve cap/join word Rust-only literal. Verdict (Chrome) not run yet.
Original claims:
1. KIND_*, READ_*, F_*, PCLIP, path-job (TILE, JOB, DRAW, ITEM, CURVE, HEAD, F_STROKE, F_EVEN_ODD, C_*, CAP_*, JOIN_*) and curve-text (SLUG, CURVE_EM, UNITS) consts are defined only in Rust; a generated prelude() prepends them as WGSL consts; .wgsl files no longer declare them. INV_UNITS = 1.0/UNITS in slug.wgsl.
2. Each pipeline's bind group layout is a Slot table in contract.rs and mod.rs builds its layouts from those tables; GLOBALS, TARGET_GLOBALS, PASS_PARAMS sizes are consts there.
3. Quad, path and curve-text shaders are assembled in contract.rs with and without dual-source; chunk runtime's common.wgsl goes through contract::common(). page_binds(gang) split out of M4Pipes::new.
4. gpu::contract::tests::shaders_agree_with_rust: naga parses+validates every assembled shader, checks constants, bindings both directions, uniform sizes, read-only vs writable storage, texture dims, stage visibility. Revert-proved (GLOBALS 64→48; writable flag flipped).
5. constants_have_one_source fails if a .wgsl redeclares a Rust-owned const (proved). flags_fit_their_words checks bit layouts (not revert-proved).
6. chunk::kinds::m4::tests::page_pass_agrees_with_rust_for_every_gang covers gangs 1..=16 (PARTIAL 24→20 proved).
7. naga =30.0.2 dev-dep with wgsl-in, matching wgpu 30; capabilities SHADER_FLOAT16_IN_FLOAT32 and DUAL_SOURCE_BLENDING passed when enabled.
Admitted limits: PARTIAL, COLUMN and other chunk constants are cross-checked, not generated; chunk shaders other than the M4 page pass are not covered.

Look for:
- Any behaviour change in the rendered output: a constant whose generated WGSL type/value differs from what the shader had (u32 vs i32, float formatting, suffixes), changed bind group layouts (visibility flags, min_binding_size, sample types), dual-source variants.
- Does the naga validation run with the same capabilities/features the real device uses (both with and without dual-source)? Could the test pass while a real device rejects the shader?
- Struct size checks: do they compare against the actual Rust #[repr(C)]/bytemuck types used for uploads, or against duplicated literals?
- Uncovered shaders (other chunk kinds): is the admitted gap honest, and is there any constant still declared in two places?
- Whether each test would still pass with its fix removed.

You may run: cargo test -p gui --lib -- gpu:: chunk::; GUI_COLD_CHECK=1 for the same; cargo clippy -p gui --all-targets -- -D warnings.

Final answer: verdict PASS or FAIL, then findings ranked important / nit / out-of-scope, each with class, file:line and a concrete failure scenario. Be concise.

