# PLOT-MARKS round 1: review brief (engine lane, cap 3)

## Scope

Issues 214 and 216. A mounted GPU plot's mark colour, bar width and bar offset are value-or-closure (`IntoValue`). They are resolved under the node's drawing tracker and updated in place, with no plot replacement. Paint and hover hit testing read the same mounted drawing snapshot. The work is uncommitted in the shared tree on master.

Read these:
- `docs/m10/plot-marks-r1-report.md`
- `docs/research-2026-11-30-plot-marks.md`
- `docs/failure-classes.md`
- ADR-0018 (GPU data chunks)

Hunks:
- `crates/gui/src/chunk/plot.rs`: bound colour, width and offset; the hover search;
- `crates/gui/src/interact.rs` and `crates/gui/src/events.rs`: pointer dispatch gives the handler the receiving node's drawing;
- `crates/gui/tests/plot_marks.rs`: tests and the seeded referee.

`crates/shadcn/src/chart.rs` belongs to PORT-content and is out of scope.

## Hunt for

- **One source of truth (classes 8 and 18).** Can paint and hover ever disagree, for example:
  - when a width or offset changes in the same frame as a data append;
  - in a frame where paint is skipped;
  - with stacked or grouped bars;
  - with a width set and then an offset, or an offset set and then a width.

  Does "setting width recentres until an explicit offset follows" hold across rebinding?
- **Invalidation (one phase of one node).** Does a colour, width or offset read invalidate only paint on the plot node? Check layout, other nodes, and chunk re-upload of the series data. Does a steady frame record 0?
- **Dispatch snapshot (classes 2 and 6).** A handler that mutates data during dispatch: does the rest of the dispatch read the mounted picture? Is anything stale kept past the next paint? Is there a leak or a per-event clone of the series data (cost)?
- **Panic, disposal and late closures (classes 1, 3/19).** Check the last good values, zero readers after removal, and no fault.
- **Referee independence (class 12).** Is the seeded referee's fresh plot truly independent of the live path, including the hit logic? The report says the old hit bug was shared by the live and cold plots and caught only by the group/row assertion. Check that assertion is independent of `plot.rs` code.
- **Cost at scale.** A chart with millions of points: does hover or binding add per-point work or per-frame allocation?
- **API final shape.** Check the `IntoValue` signatures, and that no compatibility shims are left.

## Rules

- Read-only: edit no source.
- An IMPORTANT finding needs a code path and a repro that was run. Codex names its file `crates/gui/tests/poc_<tag>.rs`; Claude names it `repro_<tag>.rs`. Delete it before you reply.
- Run only narrow tests, each plain and with `GUI_COLD_CHECK=1`:
  - `cargo test --locked -p gui --test plot_marks`;
  - `cargo test --locked -p gui --lib chunk`;
  - the plot dispatch tests the report names.
- Classify each finding as IMPORTANT, NIT or OUT-OF-SCOPE.
- Verdict: PASS or FAIL.
