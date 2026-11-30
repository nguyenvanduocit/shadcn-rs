You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Disk is tight, so build only what you need. Other agents are editing right now: FIELD-REC (crates/gui/src/field.rs, compositor/input_log.rs, compositor/thread.rs, lib.rs, clock.rs, replay), SLICE (gui component/, element.rs, layer.rs, layout/, primitives, shadcn), S9B (shadcn components), and untracked crates/shadcn/tests/repro_cl*.rs. If the build breaks briefly, wait and retry. Failures in those areas are not this round's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted. Both changes here are crate-private (InputState in crates/gui/src/interact.rs tests module; chunk::timing / Runtime in crates/gui/src/chunk/). You may add your repro as ONE temporary #[test] at the END of the existing test module (`mod tests` of crates/gui/src/interact.rs, or crates/gui/src/chunk/tests.rs), named `repro_<your-tag>_*`, run only that filter (`cargo test -p gui --lib repro_<your-tag>`), paste the output, then REMOVE exactly the lines you added before you finish (with your edit tool, never git restore/checkout). Touch nothing else. For public API you may instead use `crates/gui/tests/repro_<your-tag>.rs` and delete it.
A finding without a run repro is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number. Say so plainly when a repro did not reproduce; drop that finding.

SCOPE. This task's original scope is: (1) issue 113: which layers may take a key that no focused node takes (ADR-0024 layer stack); a non-modal layer holding no focus, such as a toaster, must not capture keys from the page; (2) issue 114: the data-chunk cold check (GUI_COLD_CHECK=1) panicking in wgpu when several scenarios run in parallel threads; make the shared state per-test or correctly synchronized. Rank a finding IMPORTANT only if it is a real bug or real performance/allocation problem INSIDE that scope. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. Verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways is in scope: it panics, calls back into the engine, is disposed while running, or answers late. App code built to defeat the engine is not. For those, check only that the engine reports a fault naming the cause.

TEMPORARY CODE (AGENTS.md "Bridge rule"). A defect only on the legacy render path or where legacy and run-once meet is OUT-OF-SCOPE with the note "bridge, K8".

CLASS. Tag every finding: systemic / architectural / long-term / minor. For each systemic or architectural finding, name the root cause in one line.

TINY NUMERIC DIFFERENCES are a NIT unless they accumulate, break determinism or flip a discrete outcome.

Review ENGFIX round 1 (first review). Files (see `git diff` for these): crates/gui/src/interact.rs (InputState::key, the block after the Escape handling; tests `takes_keys`, `shortcut_page`, `a_key_no_focused_node_takes_*` at the end of the tests module), crates/gui/src/chunk/runtime.rs (Runtime::new / cold / made, cold_pairs), crates/gui/src/chunk/timing.rs (TIMED_AT_ONCE, Lease, Timing::new), crates/gui/src/chunk/tests.rs (renderers_alive_at_once_keep_their_devices, chart_steps_checked_cold, chunks_checked_cold_on_eight_threads_at_once), docs/adr/0024-the-engine-keeps-the-layer-stack-and-focus-scopes.md ("Keys no focused node takes"), docs/failure-classes.md (class 17, class 7 example), docs/research-2026-11-30-engfix.md.

Claims:
1. A key that neither the focused chain nor Escape consumed now goes to the floor (the page root, or the top modal layer's subtree root, `Stack::floor`), whether nothing is focused or focus is inside some layer; it no longer goes to the top deferred subtree's root. A chain that climbed through the floor is not asked again. Window listeners follow as before.
2. Tests a_key_no_focused_node_takes_skips_a_layer_holding_no_focus and a_key_no_focused_node_takes_goes_to_the_top_modal_layer fail on the old routing (key went to "toaster") and pass now.
3. Root cause of 114 (measured): each chunk Runtime made two wgpu timestamp query sets; on Metal each is a counter sample buffer, ~32 per process; failing to create one makes wgpu-hal return DeviceError::Unexpected and wgpu-core lose the device silently, so the cold check's next buffer was invalid. With the cold check each renderer had two runtimes (4 sets): 8 parallel scenarios passed, a 9th failed.
4. Fix: the cold-check runtime holds no timestamp queries; Timing::new takes a process-wide lease (at most 8 timed runtimes, an AtomicUsize given back on drop); a runtime without a lease runs untimed (Drawn::gpu None).
5. renderers_alive_at_once_keep_their_devices (20 renderers alive) fails with the lease disabled (renderer 16 of 20 lost its device) and passes with it; chunks_checked_cold_on_eight_threads_at_once passes; chunk:: tests pass plain and with GUI_COLD_CHECK=1; the APP example tests (crates/shadcn/examples/app) pass plain and cold.

Look for:
- Failure classes 7 (nesting: focus in a layer inside a layer, a modal inside a popover, a layer whose root is not shown, the floor not shown), 12 (cold check touching live work), 16/17 (shared resources across owners), 1 (a key handler that panics), 2 (re-entry: a handler that opens/closes a layer or moves focus during dispatch).
- Key routing regressions vs Chrome/reka: a menu or select opened by pointer where focus stays on the trigger in the page and arrow keys/typeahead were handled by the layer's root; a non-modal popover/combobox whose root key handler is now never asked when nothing is focused; focus inside a modal dialog's nested popover; double-asking the floor root. Grep crates/primitives and crates/shadcn for on_key_down on layer roots that relied on the old rule.
- The lease: leak on panic or device rebuild (GpuRenderer::rebuild / take_device), ordering (lease released before the query sets are freed), lavapipe/Vulkan behaviour, whether TIMED_AT_ONCE=8 starves real multi-window use, whether anything (stress bench, devtools, tests) needs gpu timings and now silently gets None.
- Whether the tests prove their claims (would each still pass with the fix removed?).

You may run: `cargo test -p gui --lib -- interact::tests::a_key_no_focused chunk::`, the same with GUI_COLD_CHECK=1, `cargo test -p primitives --test menus --test overlays --test select_lists`, `cargo test -p shadcn --test menus_focus --test menus_direction`, `cargo test -p shadcn --example app`. Nothing broader.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro code, repro output. Confirm your repro lines are removed. Be concise.
