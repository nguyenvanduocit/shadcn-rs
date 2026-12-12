You are an independent design reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui <- primitives <- shadcn), uncommitted working tree. Read AGENTS.md first; its Principles section is canonical.

STRICTLY READ-ONLY. Do not edit any file, change git state, or run cargo. This is a review of two design documents (proposed ADRs) and their research notes; no code was written. You may read any file in the repo, including references/ (peer source code), and use grep, rg, sed -n, and the refindex MCP tools if you have them.

EVIDENCE. No finding may rest on reasoning alone. For a design review the evidence is:
1. For a wrong claim about a peer: the cited references/<repo>/<path>:a-b and what those lines actually say (quote them).
2. For a wrong claim about our code: the file:line in crates/ that contradicts it (quote it).
3. For a design that breaks an invariant (AGENTS.md Principles, docs/failure-classes.md, an accepted ADR): the ADR section, the invariant, and a concrete step-by-step scenario (inputs, sequence, what the design yields, what the invariant demands).
A finding without such evidence is at most PLAUSIBLE, never IMPORTANT.

SCOPE. Issue #1041: a public layout protocol (parent proposes a size, child picks, parent places; intrinsic measures only on explicit request) in which gui's own row/column/stack/grid/wrap and the CSS engines are written, so user code can write any layout with the engine's guarantees. Issues #1042 and #1043: one user-definable node shape read by paint, border, shadow, focus ring, clip, hit test and a11y; fills beyond linear gradients (radial, conic, image, user shader) with no first-use compile stall, deterministic replay and no redraw in a steady frame. The user asked for a long-term design "100x better" than peers. Rank a finding IMPORTANT only if it is a real flaw INSIDE that scope: a design that cannot meet a stated guarantee or an AGENTS.md invariant, a wrong factual claim the decision rests on, a missing case that the decision must answer, or a contradiction between the two ADRs. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Wording and style are NIT. Verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). User layouts, shapes and shaders that are wrong in ordinary ways are in scope: they panic, call back into the engine, are disposed while running, answer late, return NaN, loop slowly. Code built to defeat the engine is not; for it check only that the design reports a fault naming the cause.

CLASS. Tag every finding: systemic, architectural, long-term or minor. For systemic or architectural findings, name the root cause in one line.

TINY NUMERIC DIFFERENCES are NIT unless they accumulate, break determinism, or flip a discrete outcome (a hit target, a covered pixel).

Review the two proposed ADRs, round 1 (first review). Files:
- docs/adr/0052-layout-is-one-public-protocol.md and docs/research-2026-12-12-layout-protocol.md
- docs/adr/0053-a-node-has-one-shape-and-any-fill.md and docs/research-2026-12-12-shape-paint.md
Context ADRs: 0014, 0016, 0018, 0019, 0022, 0023, 0026, 0027, 0028, 0031, 0047 in docs/adr/. Our code: crates/gui/src/layout/engine/{mod.rs,typed.rs,cache.rs}, crates/gui/src/layout/lay.rs, crates/gui/src/list/, crates/gui/src/shape.rs, crates/gui/src/clip.rs, crates/gui/src/chunk/mod.rs, crates/gui/src/scene.rs, crates/gui/src/gpu/.

Claims the authors make:
ADR-0052:
1. Option 2 (one public Layout trait; row/column/stack/grid/wrap and CSS flex/grid/block written in it) beats option 1 (finish ADR-0027 privately) and option 3 (status quo).
2. The protocol already exists privately in typed.rs; making it public moves typed.rs behind a trait with identical boxes and counts (steps P0-P5 move no pixel).
3. Site counts: shadcn 161 of 179 containers (90%) move straight to row/column, 12 growers need CSS's automatic minimum; chatcn 3022 of 3314 (91%), 559 growers.
4. Targets: each leaf measured at most twice per pass at any nesting depth (vs Flutter IntrinsicHeight d+1 / O(N^2)); user layouts need no invalidation code (params/slots compared by value, child reads recorded, cold-check); a panicking/NaN/double-laying/unplacing user layout yields a named fault and a correct frame; lazy user layouts over 10^7 items with O(log n) seek and a stable anchor; user layouts run in parallel islands with identical work on every schedule.
5. Risks admitted: one dyn call per node and a downcast per child on the hot path; the two-measure budget as a public contract may not fit constraint-solver layouts; chatcn port pixel drift.
6. Proposes failure classes 48-52.
ADR-0053:
7. Shape gains an Outline variant (polygon, unit path, or an OutlineSource trait), resolved once after layout into one value read by paint, border, focus ring, shadow, child clip, hit test and a11y.
8. Outline evaluation reuses the existing Slug curve bands extended with nearby curves into one signed-distance function ported line for line to WGSL and Rust; hit = distance <= 0, which equals painted coverage >= 1/2, so paint and hit cannot disagree; border, ring, spread, inset shadow and hit slop are distance offsets; Rect/Rounded/Stadium/Superellipse keep their current shader paths (no pixel moves).
9. Fills: radial, conic (CSS geometry), image, user shader; colour-space interpolation (OKLab default), no aliasing at hard stops or the conic seam, position-only dither.
10. User shader = one WGSL fn fill(in, u), uniforms declared once for Rust and WGSL; clip, coverage, opacity, blend stay in the template; one pipeline per shader built at startup from register; 0 pipelines built after the first frame.
11. Morphs and animated shaders run as compositor tracks on the render thread; a paused fill repaints nothing.
12. Targets vs peers: Flutter/Skia 20-200 ms first-use stall; Compose rebuilds morph paths on the UI thread; Chrome rebuilds a clip path per hit query; Flutter, Compose, Makepad hit-test the rectangle in common cases; Skia fast shadows only rect/rrect/circle; Flutter snaps morph at midpoint; Compose morphs only polygons.
13. Risks admitted: per-pixel cost of outline clips (fallback mask atlas); CPU/GPU edge disagreement (new class 49, GPU readback referee); GPU hangs caught only after the fact; startup time grows per shader; WebGPU may still compile at first draw.
14. Proposes failure classes 48-50.
Both: ADR-0052 assumes a child's shape is in its own unturned box coordinates, mapped by the transform chain; ADR-0053 assumes the shape derives from the border-box size and never changes layout.

Look for:
- Citation accuracy: sample at least 8 peer citations per ADR (weight the ones a decision rests on, and every "peer X fails at Y" claim) and check the cited lines say what is claimed. A decision resting on a misread peer is IMPORTANT.
- Claims about our own code (typed.rs already is the protocol; Slug bands exist and can carry nearby curves; compositor tracks exist; Shape hit data; list window contract): verify against crates/.
- Whether "identical boxes and counts" for P0-P5 is credible given what typed.rs, flex.rs, grid.rs, block.rs, inline.rs and the CSS bridge really do (ADR-0027 "The bridge between the two").
- Whether "each leaf at most twice per pass at any depth" holds for nested hugging columns, a CSS container under a typed one and vice versa, baselines (see commit 7c36def9, cache::moved), and text whose height depends on width.
- Whether "no invalidation code in user layouts" keeps AGENTS.md "a read invalidates one phase of one node" and the cold-check referee independent of the live path.
- Whether the public trait keeps the generic-edge rule (AGENTS.md: a generic fn taking a closure or element only boxes or forwards; dyn at most once per user-code call, never per read).
- Whether hit = SDF <= 0 truly equals painted coverage >= 1/2 under AA, transforms (non-uniform scale, perspective if any), stroke-only shapes, even-odd fills, and device-pixel snapping (ADR-0006, ADR-0031).
- Whether "0 pipelines after the first frame" is achievable on wgpu/WebGPU and with pipeline variants (blend modes, sample counts, formats, HDR targets); whether startup cost is bounded.
- Determinism of user shaders across GPUs vs AGENTS.md replay (what is promised, what the cold check compares).
- Failure-class numbering collision: both ADRs propose classes from 48. Check docs/failure-classes.md for the current last number and say what each ADR should use.
- Contradictions between the two ADRs (coordinate spaces, who owns transforms, a11y bounds of a rotated custom-shaped child, hit testing of a child placed by a user layout with rotation).
- Whether each "100x" target has a concrete measurement (harness, generator, bench, live check) and whether the target is honest relative to the evidence.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, the ADR section, the evidence (quoted lines with file:line), the scenario. Be concise.
