You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Disk is tight, so build only what you need. Other agents are editing the scroll gesture (crates/gui/src/compositor/*, scroll.rs gesture parts, clock.rs LOGICAL, interact.rs, window*, gui-display, shadcn message_scroller.rs) and the GPU clip tree (clip.rs, gpu/*, scene.rs paint parts, devtools.rs, presented_routing.rs) right now. If the build breaks briefly, wait and retry. Failures in those areas are not this round's — known: list::virtual_list::tests::many_wheels_keep_one_hide_timer and ten_million_rows_build_only_the_window hang (scroll WIP), shadcn message_scroller history_prepended test fails (scroll WIP).

SCOPE. F1 (ADR-0028 registry): process state is forked/shared/fresh by declaration; ids a caller can hold never repeat across a fork/cold check and rollback; fork handles are generation-checked and dead after rollback; list height loans and reorder commits are compare-and-swap; nothing outside world (callbacks, queues) runs inside a fork. Rank IMPORTANT only real bugs/perf problems inside that scope. Report others as OUT-OF-SCOPE one line each. Minor = NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding: systemic / architectural / long-term / minor; for systemic/architectural name the root cause in one line.

Review F1 round 5 (fix round 4 after review r4; prior findings in /tmp/m10/f1-codex-r4.md and the fix brief /tmp/m10/f1-fix-r4.md). Files: crates/gui/src/engine.rs (unique_id, IdKind, ID_CURSORS, ForkSlab, ExtentTree::same if there), crates/gui/src/reactive/runtime.rs (next_generation), crates/gui/src/list/{virtual_list,view,columns}.rs, crates/gui/src/clock.rs (take_due), crates/gui/src/component.rs (run_post), crates/gui/src/focus.rs (GONE), crates/gui/src/mailbox.rs, crates/gui/src/holder.rs, crates/gui/src/access.rs, crates/gui/tests/{process_state,handles_in_release}.rs, crates/primitives (listbox Held fork_policy, select, toast, sonner, tooltip, drawer, hover, menubar), crates/shadcn/src/select.rs, docs/adr/0028-a-frame-can-fork-in-release.md. Use git diff on these.

Claims:
1. RC1: id cursors live in a [Shared] ID_CURSORS map inside engine::unique_id(&'static IdKind), live and fork cursor per kind, starting at none; every counter is a plain static IdKind; lint forbids any [Fork] Cell<u64> outside COUNTS. Tests engine::tests::the_first_ids_of_two_threads_differ, a_shared_init_in_a_check_keeps_an_id_no_live_handle_gets_again.
2. RC2: reactive arena uses one slot-generation rule: Runtime::next_generation never logged/truncated, only grows; exhausted slots retired. Tests a_signal_kept_from_one_check_is_dead_in_the_next, a_kept_fork_handle_names_nothing_over_two_checks.
3. RC3: loans are Lent{loan,shape,holder}; release_heights ends only its holder's loan; refused Views requests re-ask via wait_for_heights outside borrow and never in a fork. Tests view::tests::a_loan_another_holder_took_survives_a_views_drop, views_remounted_before_the_old_ones_go_end_sorted, two_views_on_one_list_take_turns.
4. RC4: commit_reorder is the single commit for reorder and reorder_with, validating loan/shape/unseen measures, heights-tree identity (ExtentTree::same, root pointer), anchor, scroll request+revision, focused row, window, end flags; all-or-nothing; plain reorder returns bool. Tests a_mapping_that_scrolls_refuses_either_reorder_and_the_scroll_stands, a_splice_inside_plain_reorders_mapping_is_not_lost.
5. RC5: no callbacks in a fork: clock::take_due empty in a fork; run_post skips hooks; mailbox deliver, effect flush, cleanups, list release waiters silent; audit table in ADR-0028 rule 5. Tests clock::tests::a_check_runs_no_timer_callback, component::tests::a_check_runs_no_after_layout_hook.
6. Held::fork_policy returns HeldFork; Bound::set refuses Outside values in a fork. Test listbox::tests::a_fork_writing_a_value_only_the_outside_writes_is_loud.
7. FocusRoot::drop while the focus map is busy defers removal to a logged GONE set. Test focus::tests::a_window_dropped_while_its_focus_is_read_leaves_no_entry.

Look for:
- Any id/handle type a caller can hold still minted from forked state or a path that resets cursors (thread exit, init in a cold check, IdKind keyed wrongly so two kinds share a cursor).
- ExtentTree::same by root pointer: can a write keep the same root (in-place mutation, Rc::make_mut with refcount 1) so a changed tree compares equal? ABA when a tree is dropped and a new one allocated at the same address?
- Re-ask path: livelock, lost wake, re-ask after the Views is dropped, waiters growing without bound.
- Callback entry points the audit missed (on_unmounted, scroll handle hooks, devtools/MCP, access actions, animation tick, drop glue running user closures in a fork).
- GONE set: entries leaking if the map is never used again; rollback interaction.
- Generations: u32 exhaustion retire path correct; memory growth of next_generation.
- Allocation or O(n) work added on steady frames (bench message-scroller earlier regressed +12% from slab reads).
- Whether each test would still pass with its fix removed.

You may run: cargo test -p gui --lib -- engine:: reactive:: clock:: focus:: component:: list::view list::columns mailbox holder access (skip the two hanging list tests with --skip many_wheels_keep_one_hide_timer --skip ten_million_rows_build_only_the_window); cargo test -p gui --test process_state --test handles_in_release; cargo test -p primitives --lib listbox select; GUI_COLD_CHECK=1 on the same gui lib filters.

Final answer: verdict PASS or FAIL, then findings ranked important / nit / out-of-scope, each with class, file:line and a concrete failure scenario. Be concise. Write your full report also to /tmp/m10/f1-<codex|opus>-r5.md is NOT allowed (read-only) — just return it.
