# PLOT-HOVER round 1: review brief (engine lane, cap 3)

## Scope

Issue 220. A mounted plot re-hits under a resting pointer when its drawing changes: a resize, a data append or a mark change. `Plot::on_hover` gets the new result, including a change to no hit and a leave, in the frame that paints the changed plot. There is no synthetic pointer move. Steady frames skip the hit query. Ordinary nodes keep their storage size. The work is uncommitted.

Read these:
- `docs/m10/plot-hover-r1-report.md`
- `docs/research-2026-12-01-plot-hover.md`
- `docs/failure-classes.md`
- ADR-0018
- commit c2449457 (PLOT-MARKS: shared paint and hit geometry)

Hunks, all uncommitted:
- `crates/gui/src/chunk/*`
- `crates/gui/src/interact.rs`
- `crates/gui/src/events.rs`
- `crates/gui/src/element.rs`
- `crates/gui/tests/plot_marks.rs`
- `crates/shadcn/tests/content_measure.rs`: the two chart regressions are no longer ignored

Out of scope: other diffs in the tree, which belong to K8-PORT, BIND-VALUE and FIELD-GATE.

## Hunt for

- **Ordering (classes 6, 8).**
  - In the frame that paints the new picture, does `on_hover` see the same geometry as the paint, or the previous frame's?
  - A handler that changes data during the re-hit: does it loop? Is it bounded?
  - A resize and an append in the same frame.
  - Two plots, one under the pointer.
- **Edges.**
  - The pointer outside the plot while the plot grows under it: does it enter?
  - The plot shrinks away from the pointer: does it leave?
  - The pointer over an overlay that covers the plot: no re-hit should happen.
  - A scroll that moves the plot under the pointer.
- **Panic, disposal, late writes (classes 1, 3, 19).**
  - A handler that panics.
  - A plot removed while hovered.
  - A write after removal.
- **Cost.**
  - No hit query in a steady frame.
  - No work when the pointer is not over a plot.
  - The new handler field adds no memory per ordinary node. Check the size claim.
- **Referee independence (class 12).** The seeded resting-pointer steps are judged against a fresh plot hovered at the same pixel. Is that independent of the live re-hit path? Does a broken variant (no re-hit) fail it?
- **Interaction with the existing resting-pointer convergence.** Check the `boxes_moving_under_a_resting_pointer...` test: does a node change and a drawing change in one frame deliver both, once each?

## Rules

- Read-only: edit no source.
- An IMPORTANT finding needs a code path and a repro that was run. Codex names its file `crates/gui/tests/poc_<tag>.rs`; Claude names it `repro_<tag>.rs`. Delete it before you reply.
- Run only narrow tests, each plain and with `GUI_COLD_CHECK=1`:
  - `cargo test --locked -p gui --test plot_marks`
  - `cargo test --locked -p gui --lib chunk`
  - the dispatch and hover unit tests the report names
  - `cargo test --locked -p shadcn --test content_measure -- --ignored`
- Classify each finding as IMPORTANT, NIT or OUT-OF-SCOPE.
- Verdict: PASS or FAIL.
