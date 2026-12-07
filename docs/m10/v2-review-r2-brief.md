You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), branch m10-style. The change under review is commit 1c176f5 (`git show 1c176f5`).

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Disk is tight; build only what you need. Other agents are editing now: crates/gui-display/, crates/gui/src/{clock,window}.rs, compositor/thread.rs (D1), crates/gui/src/list/*, layout/engine/cache.rs, sum_tree.rs, stress scenes.rs (list fixes). If the build breaks briefly, wait and retry.

SCOPE. Task V2 (plan docs/plan-2026-11-21.md row V2): the cold check (an incremental frame must equal a cold build) runs in CI and in stress; scenarios that measure with it off get a cold twin; the reactive oracle covers dynamic deps and dispose. In this round it also fixes the root cause of a cold-frame difference: `focus_within` of ancestors visited before the focused node. Rank IMPORTANT only real bugs or real performance/allocation problems inside that scope (focus_within/focus path correctness, live vs cold parity, CI cold step, the cold twins). Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag systemic / architectural / long-term / minor; root cause in one line for systemic/architectural.

Review V2 round 2 (round 1 reviewed only the CI/test plumbing; the focus fix is new). Files: crates/gui/src/layout/{mod,write,place,phases,patch}.rs, crates/gui/src/interact.rs (focus_at parts already landed in de6df25 — look at InputState::sync_focus and UiState::focus_at), crates/gui/src/app.rs, crates/gui/src/testing.rs, crates/gui/tests/{cold_focus_within,compose_alloc,drag_alloc,layers_alloc,text_alloc,interaction,seeded}.rs, crates/gui/src/reactive/tests.rs, crates/primitives/tests/laid_out_alloc.rs, crates/shadcn/examples/stress/main.rs, .github/workflows/ci.yml, docs/adr/0012.

Claims:
1. Where the focused node lies (path, layer) is worked out once in InputState::sync_focus from the window's focused id and the frame the next one is built over, stored in UiState::focus_at; live and cold passes read it before descending: patch.rs resolve (node flags), place.rs scroll children's focus_within, the flags sync_focus writes. Removed LayoutTree.focused/focused_layer, the by_focus lookup per pass in write.rs, and the walk-time update in patch.rs.
2. sync_focus rewrites flags when the focused node's path changes too. app.rs lay_out calls sync_focus before every later pass (behaviour change: before, only when focus was lost).
3. K2 flag sources woken via the same wake with the FocusWithin bit.
4. Tests: cold_focus_within.rs an_ancestors_focus_within_is_the_same_in_a_cold_frame (closure) and ..._flag_source_... — both fail with the old lookup; shadcn callbacks tags_input tests now pass under GUI_COLD_CHECK=1.
5. phases.rs 8 check_cold(false) tests run through both_passes; component/tests.rs:1134 left on purpose (expects a cold failure).
6. Earlier round: CI cold steps, stress --cold (errors without debug assertions and on explicit threads), ITERATIONS knob, oracle dispose assert, ADR-0012.
Admitted: when the focused node gets a new path in the final layout pass of a frame, ancestors' focus_within is one frame behind (live and cold agree; old code had the same lag).

Look for:
- Is the admitted one-frame lag a visible bug (focus ring on a container lagging a frame after a reorder / virtual list move / dialog open)? Could focus_at be stale in other cases: focus moved by a handler during the frame, focused node removed, layers (popover/dialog), virtual list rows recycled, focus in an inline/text node?
- sync_focus before every pass: cost per pass (allocation, path clone each pass?), steady-frame allocations.
- Is the cold build truly independent of live state now (does cold read anything derived from the live tree)?
- CI step: does the workflow actually run the cold check on all crates, with debug assertions?
- Whether each test would still pass with its fix removed.

You may run: cargo test -p gui --test cold_focus_within; cargo test -p gui --lib -- layout:: interact:: focus::; GUI_COLD_CHECK=1 for those; cargo test -p shadcn --test callbacks (with and without GUI_COLD_CHECK=1); cargo test -p gui --test interaction.

Final answer: verdict PASS or FAIL, findings ranked important / nit / out-of-scope with class, file:line and a concrete failure scenario. Be concise.
