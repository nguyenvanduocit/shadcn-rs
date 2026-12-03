# EPHYRA: property-based tests of the engine with ephyra (D200)

Crate: `crates/gui-pbt` (test-only, `publish = false`, ephyra `=0.0.1` default features). Properties are in
`crates/gui-pbt/tests/`; shrunk counterexamples are plain `#[ignore]`d tests in `tests/repros.rs`.
Run one: `cargo test -p gui-pbt --test <file>`; longer: `EPHYRA_TESTS=n EPHYRA_SEED=s EPHYRA_FAILURES=n`.
`.ephyra/` (regressions, reports) is git-ignored in the crate.

## Properties and where "correct" comes from

| Property (file) | Checks after every step | Source of "correct" |
|---|---|---|
| `reactive_graph` (`reactive_graph.rs`) | A growing graph (signals, computeds and effects with dynamic read sets, effect-written "mirror" signals, computeds/effects that panic on one value, batches with a read inside, triggers, disposal by handle or scope): every node reads as a full recompute; effects see current values, run once when what their last run read changed and never when nothing in their cone did; disposed effects never run; the root scope's dispose returns `graph()` to its baseline | `reactive/tests.rs` (`seeded_graph`, bug_1..6, "a value written and written back in a batch wakes nothing", "a panicking computed computes again when read"), `Signal::set` / `batch` docs, AGENTS.md threat model (panicking app code) |
| `reactive_graph_no_panics` (same file) | The same with no panicking app code: separates panic-recovery defects from the rest | as above |
| `collection_round_trip` (`collection.rs`) | A reader that catches up with `changes_since` + `apply_changes` holds exactly the contents (unique items, so a wrongly kept item shows); contents match a `Vec` | `Collection` / `apply_changes` docs (ADR-0012) |
| `keyed_each` (`keyed_each.rs`) | Random item edits with duplicate keys, several per frame: frame equals a cold rebuild; rows' text (key, tracked item, tracked index) in order; each kept (key, occurrence) keeps its layout node id; mounts/unmounts per commit equal the occurrence-count delta | `each` docs (K4a/K4e, ADR-0026), `Scenario::check_cold` referee |
| `virtual_list` (`virtual_list.rs`) | Wheel, fraction, `scroll_to_row`, `scroll_into_view`, `scroll_to_end`, resize, data splices, rows of mixed heights: cold rebuild; rows built == data's rows of `ListState::window`, in order, with `ListRow::index`; edge to edge; cover the viewport unless the data ends; a jumped-to row is at the top (or clamped), an into-view row is whole | `virtual_each` / `ListState` docs (K4c, ADR-0014/0032) |
| `extent_tree_model` (`extent_tree.rs`) | `ExtentTree` vs a sparse model up to 10M rows: len, estimate, extent, height, is_measured, offset_of, row_at, set's result, splice, reset, reorder (one-to-one maps); `is_valid` | `ExtentTree` docs (ADR-0014) |
| `selection_model` (`selection.rs`) | `Selection` vs flags: contains, count, ranges sorted/disjoint/apart, after select/deselect/toggle/select_all/clear/splice | `Selection` docs |
| `input_log_round_trip` (`input_log.rs`) | `InputLog::parse(log.write())` equals the log (times at nanosecond grain), and the text is a fixed point; events with any Unicode text, observations of every kind, v2 and v3 logs | `InputLog::write` doc: "which `Self::parse` reads back the same" (ADR-0040) |

The engine's time and randomness are untouched: ephyra seeds only generate inputs.

## Findings

Real bugs, each a shrunk `#[ignore]`d test in `tests/repros.rs` and an EPHYRA row in `docs/issues.tsv`:

1. Reactive, failure class 1: a computed whose body panicked answers its stale pre-write value to the next read
   (flags left `MUTABLE` by `update_computed` + `RunGuard::drop`). Downstream it makes effect-written signals
   and effects never converge after a transient panic mid-flush; the four other `reactive_graph` signatures
   (stale mirror, stale effect value, stale read inside a batch) all need a panicking computed and vanish in
   `reactive_graph_no_panics`, so they are counted as this root cause until it is fixed and re-run.
2. Reactive: `Signal::trigger` sets `Slot::forced`, which only `signal::changed` clears; a reader woken
   directly, or no reader at all, leaves it set, and a later batch that writes a value back wakes the
   effects again (an extra run, no wrong value). Every failure with panics off (3 x 30k cases) has a trigger.
3. `gui::list::Selection::splice` with `removed == 0` selects rows inserted right after a selected range.
4. Input log: a multi-line `Header::source` reads back joined with spaces (found reading `parse`; minor).

Cases run (3 seeds each, `EPHYRA_FAILURES=10`): extent_tree, selection, collection, reactive_graph (both)
30k each per seed; keyed_each and virtual_list 600 each per seed (cold check on); input_log 100k per seed
at `EPHYRA_MAX_SIZE=100`. Clean: extent_tree, collection, keyed_each, virtual_list, input_log.

Triaged as test bugs (fixed in the test): `virtual_list` expected a jumped-to row at the viewport's top when
all rows fit (the start clamps it).
