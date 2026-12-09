You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs. It is a Rust GPU GUI library with crates gui ← primitives ← shadcn, and gui-display holds the one OS boundary. You are reviewing the uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with `SHADCN_RS_AGENT=<your tag>`. Build only what you need.

Other agents are editing these areas right now: crates/gui/src/gpu/{frame.rs,tests.rs,contract.rs,read.rs,read.wgsl}, paint.rs and scene.rs (BACKDROP-ISO); app.rs, clock.rs, field*, compositor/replay.rs and tests/field_replay.rs (REPLAY-DOCS); clip.rs, compositor/compose.rs, style.rs and chatcn (SCALE-HIT); list/virtual_list.rs, scroll.rs and message_scroller.rs (MSG-SCROLL). If the build breaks briefly, wait and retry. Failures in their areas are not this round's. In particular, the clippy failure at gpu/tests.rs:2360 and the public API snapshot drift are already filed (issues 807 and 808).

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro test, with the observed output pasted. To run it, you may create ONE file `crates/gui/tests/repro_<your-tag>.rs`. It is an integration test and may use the public API and the `testing` feature. Run only that target (`cargo test -p gui --features testing --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else.

If the scenario needs crate-private API, give the repro as a unit test, name the module it belongs in, and mark it "not run: needs private API"; it still needs the full code path. A finding without a repro test is at most PLAUSIBLE, never IMPORTANT. Timing findings need a measured number. If a repro did not reproduce, say so plainly and drop that finding.

SCOPE. This task's original scope (D284, ADR-0049, D285 and D286): during an interactive window resize, every frame the OS composites is laid out at the exact window size. No frame is ever stretched. A late frame shows 1:1, pinned to the top-left, after a bound B = clamp(2 refresh intervals, 8 ms, 34 ms). The main thread never waits longer than B. This covers macOS (pin plus the transaction handoff), Windows (DX12 DirectComposition, bounded wait in WM_SIZE), Wayland and X11 (bit gravity; compositor sync is a documented limit). The engine must stay correct when app code is slow, panics, or answers late.

Rank a finding IMPORTANT only if it is a real bug or a real performance problem INSIDE that scope. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. The verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways is in scope: it panics, calls back into the engine, is disposed while running, or answers late. App code built to defeat the engine is out of scope; for that, check only that a fault names the cause.

CLASS. Tag every finding with a class:
- systemic: the same kind of bug appears in many places or paths.
- architectural: a design or ownership flaw, where the right fix is a redesign.
- long-term: debt or a risk that grows with scale or time.
- minor: a local, one-off issue.
For each systemic or architectural finding, name the root cause in one line.

TINY NUMERIC DIFFERENCES that cannot be seen are a NIT, unless they accumulate, break determinism, or flip a discrete outcome.

Review RESIZE-SYNC round 1 (first review). Design: docs/adr/0049-live-resize-presents-the-frame-laid-out-at-the-window-size.md. Engineer handoff: docs/m10/handoff-resize-sync.md.

Files:
- gui-display: crates/gui-display/src/{macos.rs,lib.rs,x11.rs}, crates/gui-display/Cargo.toml, crates/gui-display/tests/sites.rs.
- gui: crates/gui/src/compositor/{resize.rs (new),thread.rs,mod.rs}, crates/gui/src/window.rs, crates/gui/src/testing.rs, crates/gui/src/gpu/mod.rs (only Virtual at about 239, Window present/take/remake/drop at about 300-640, and the instance options), crates/gui/Cargo.toml.
- Tests and example: crates/gui/tests/resize_sync.rs, crates/gui/tests/resize_measure.rs, crates/gui/examples/live_resize_check.rs.
- Workspace and docs: Cargo.lock, tools/measures.txt, docs/failure-classes.md (class 36), and the ADR-0015 and ADR-0029 edits.

Claims:
1. After a size or scale change, the render thread configures the surface at once. It then presents only a frame whose commit is laid out at the configured size and scale. Commits at superseded sizes are applied but never presented. At B it falls back to the 1:1 top-left canvas blit (compositor/thread.rs:786, 1809).
2. macOS: gui-display pins the content layer and every CAMetalLayer to the visual top-left, with implicit actions off, at create, on resize and after remake (gui-display/src/macos.rs:854). Three unsafe sites were added and pinned in tests/sites.rs and ADR-0029.
3. macOS: the main thread waits at most B on one per-window slot (compositor/resize.rs:131). The render thread acquires with presentsWithTransaction only for the handed-off texture. Main presents it inside AppKit's resize transaction, under the slot lock. A transaction texture is never presented by the render thread outside a transaction.
4. Windows uses DX12 with the DirectComposition swapchain and a bounded wait. X11 sets bit_gravity NorthWest (x11.rs:151). Wayland holds commits. None of these were run; only aarch64-apple-darwin is installed.
5. Tests: 11 scripted integration cases in tests/resize_sync.rs pass plain and with GUI_COLD_CHECK=1. Three resize unit tests pass in the gui lib. The baseline hold test (`resize_sync_holds_the_old_layout_until_a_matching_commit`) was red before the change. The referee's other broken variants are explicit test mutations.
6. Live macOS run (busy host): all 40 layer sizes matched and were top-left pinned. Main presented 36 matching textures. Four steps timed out or declined, one matching present exceeded the 33.3 ms bound, and three steps measured 157–178 ms in the handler, including flag changes (issue 801).
7. RESIZE-MEASURE harness: type-checks and passes clippy, but was not run because of load. The chart-only upload count is deferred (issue 796).

Look for:
- Every class in docs/failure-classes.md that this change touches, especially 1, 3, 11, 22, 30, 33 and the new class 36. Say which ones you probed. If a finding fits no class, propose a new one.
- The main-thread bound. Can the main thread block longer than B? Check the 157–178 ms measurement in claim 6. Is the wait truly bounded, including lock acquisition, the present under the lock, waitUntilScheduled, and flag toggles? Can the render thread hold the slot lock across a GPU wait, an acquire or a configure?
- Deadlock and ordering. Main waits on render while render needs anything from main: winit calls, the event loop proxy, surface remake on main (gpu/mod.rs:616), or window close mid-wait. Also re-entrant Resized while waiting.
- A texture acquired with presentsWithTransaction that is never presented, presented twice, presented on the render thread, or dropped after its surface was reconfigured or remade. Device loss, occlusion, a scale change across displays, and close during the hold.
- Whether the hold can starve presentation forever: animations, a UI thread that never commits the new size, a panicking app or UI. The fallback must still fire at B.
- Whether the referee and the generator are independent of the live path and would fail with the fix removed. Does any test pass trivially?
- Steady frames: no allocation, lock or extra work added per frame outside a resize. Is anything in `testing`-only cfg used by the release path, or the reverse?
- Unsafe in gui-display: one op per block, SAFETY comments that hold, main-thread-only AppKit and CoreAnimation calls, retain and release correctness.
- Windows, X11 and Wayland code that cannot compile or that misuses the API. These targets are not installed here, so review them by reading.
- A new or changed fn in gui that is generic over a closure or element: does it erase at the edge (D262, D269)?

You may run:
- `cargo test -p gui --features testing --test resize_sync` (plain, and with GUI_COLD_CHECK=1).
- `cargo test -p gui --lib resize_sync`.
- `cargo test -p gui-display` filtered to the layer and sites tests.
- Your own repro target.
Do not run full suites or the live example.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding needs its class, code path (file:line), repro code, and repro output (or "not run: needs private API"). Confirm your repro file is deleted. Be concise.
