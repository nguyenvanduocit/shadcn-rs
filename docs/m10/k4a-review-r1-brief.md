Code review of a Rust UI toolkit's new run-once control nodes (nothing security related).

Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style. The change under review is task K4a's uncommitted code on top of commit e7c9e49:
- crates/gui/src/component/control.rs (new)
- crates/gui/src/component/control/tests.rs (new)
- its hunks in crates/gui/src/component.rs: `control` on ComponentElement, `control`/`range` on Instance, splicing in expand, expand_control, and ColdFrame::resolve calling the referee.

Other uncommitted work belongs to other tasks; ignore it:
- F1b, ADR-0035: engine/, Ends, retiring, lends.
- SCROLL: compositor/, window.rs.
Those tasks may break the build for a while. If they do, wait and retry.

Read-only, with one exception: you may create ONE regression test file, crates/gui/tests/repro_<your-tag>.rs, run it, and delete it. If the scenario needs private API, give it as a unit test you describe instead. No git writes, no cargo clean. Use CARGO_BUILD_JOBS=4.

Read first:
- docs/adr/0026-a-component-runs-once.md: its invariants, its K3 table, and "Revisit when".
- docs/plan-2026-11-21.md: the K4a row (about line 808) and the Zgui/Burin check cases (about line 801).

Claims (this round covers the core only; signatures and lints are out of scope):
1. each(items, key, view), show(when, view).or_else(view) and dynamic_view(which, view) are control nodes, built as instances in the existing tree. show and dynamic_view are an each over a one-row list.
   - A row's view runs once, untracked, in its own scope.
   - The row then hands back the same element every frame. Its root is placed by a key no other row ever gets, so its layout node survives a move.
   - The parent splices rows into its own children, with no extra box.
2. A keyed diff with LIS, like Vapor's createFor:
   - a reorder mounts nothing;
   - a one-place rotation is exactly 1 move;
   - a kept key gets its new item and index through signals, without running its view again;
   - duplicate keys are reported and nothing is lost;
   - cleanup runs exactly once after the last unmount;
   - focus stays with its key.
3. The cold check has no structural undo log. The cold frame never runs the commit: it lists from the source and reuses live rows by (key, occurrence). An independent referee (control::referee, run at the start of ColdFrame::resolve) compares the sources with what each node gave its parent and with each row's signals. It shares no code with the diff. Blocking an insert, a move, or a row-data write makes the check fail.
4. Allocations per commit are flat in the row count: rotate 34/31 and unchanged 14/14, at 1k/10k rows. In release at 10k rows: mount 44.7 ms, reverse 9.7 ms, rotate 9.2 ms, shuffle 11.0 ms. Each commit is O(n) in time, because the source hands over the whole list.
5. Recycling near the end of 10M rows keeps the same key for bounds, paint, hit testing and a11y.

YOUR MAIN JOB: judge whether the ADR-0026 invariants hold by construction, and whether the referee really is independent of the diff. Areas to examine:
- **The diff and LIS:** moves with duplicate keys, keys that change type or occurrence, many inserts and removes in one commit, an empty list, a list going from 1 to 0 to 1, and a source that changes inside a view (re-entrancy).
- **Identity:** a row's scope, signals and layout node across moves, across removal and re-insertion of the same key (a new instance or the old one?), and across nested each.
- **Cleanup:** order, exactly-once, a panic inside a view or a cleanup, and disposal of the whole control node.
- **The referee:** can a live bug pass it? For example a wrong order the referee also computes wrongly, or stale row signals the referee does not compare. Does it cost much in debug?
- **Interaction with the old path:** the legacy(element) boundary, and old-path components inside rows. The known limit is that unkeyed siblings after a control node get their layout path from their position until K4e; judge whether that is documented and safe.
- **Cost:** confirm "nothing allocates per unchanged row". Judge whether O(n) per commit at 10k rows fits a 120 Hz frame with margin, and whether it blocks the M11 scroll targets.

EVIDENCE: an IMPORTANT finding needs file:line for each step, a regression test given in full, and the output of running it. Without a run it is at most PLAUSIBLE. Performance findings need a measured number. Tag each finding systemic, architectural, long-term or minor.

You may run:
- cargo test -p gui --lib component:: (plain and with GUI_COLD_CHECK=1)
- cargo test -p gui --release --lib component::control::tests::k4a_timing -- --ignored --nocapture
- your one repro target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Confirm your repro file is deleted. Be concise.
