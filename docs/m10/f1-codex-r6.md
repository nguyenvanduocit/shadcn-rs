Codex r6 (F1): FAIL 7
1. Systemic: raw closures bypass call_out: on_click via in_owner (element.rs:144, app.rs:418), Layer::ask on_dismiss (layer.rs:279) run in a fork; side effects survive rollback.
2. Architectural: reorder ReadSet misses window focus: first `to` moves focus A→B (window signal), State::focus_row unchanged → Seen matches → commit writes A's mapped row, clears keys. virtual_list.rs:1193,1626, focus.rs:325.
3. Architectural: suspended allocation changes live slot numbers: fork entry slot 0, then live (suspended) entry gets slot 1, keeps it after rollback; live-only run gives slot 0. Reactive arena appends suspended after fork nodes too. engine.rs:548,1898, runtime.rs:657. Test checks only liveness + gen bit.
4. Systemic: suspended Keyed made via engine::live(|| owner.run(Keyed::new)) on existing owner: slab keeps memo, but on_cleanup is written to the owner's logged node → rolled back → leak after owner.dispose(). holder.rs:775, runtime.rs:2091, holder.rs:1054.
5. Systemic: run_when_live takes whole batch; one panicking action unwinds and drops the rest (incl. Views release) → waiter blocked. engine.rs:1030,1482, view.rs:372.
6. Systemic: last Rc of live FocusRoot dropped in a fork: drop removes entry and disposes signals transactionally; rollback restores them after owner gone; GONE insertion rolled back → leak per window. focus.rs:94,40.
7. Architectural: Keyed memo fork_clone clones whole HashMap on first cold write (1M keys) — violates logged-handle cost bound. holder.rs:718, engine.rs:668.
