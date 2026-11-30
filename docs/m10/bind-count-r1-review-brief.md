# BIND-COUNT round 1: review brief (engine lane, small, cap 3)

## Scope

D140 and issue 195. `PhaseBinding::evaluate` (`crates/gui/src/layout/binding.rs` ~336) now calls `component::count_binding()` after the cached-value return. Read:
- `docs/m10/bind-count-brief.md`
- `docs/m10/bind-count-r1-report.md`

Changed:
- `binding.rs`: one line.
- `crates/gui/tests/bind_count.rs`: new, with a seeded generator.
- `crates/gui/tests/layer_policy.rs`, `text_input_mode.rs` and `components.rs`: one expected count each.
- `docs/m10/measures.tsv`: D140 rows appended.

## Check

1. **Run counting.** Does the counter count only real closure runs?
   - A cache hit adds nothing, and neither does a steady frame.
   - A panic run counts once.
   - A cold rebuild does not count, or if it does, that doesn't distort live frames.

   Is there any path where one source change counts twice, or where a run is missed? For example a probe evaluation, the held-value path, or a tab-after resolved twice in one settle.
2. **Generator and referee.** `bind_count.rs` computes the expected count from the source edits on its own. Would removing the counter fail it? The report says it was red without the counter.
3. **The seven +N cases in the report.** Each must be a real closure run, with nothing re-running when its source hasn't changed. Recheck at least overlay/dialog-open and menu/submenu.

## Rules

- Read-only: edit no source.
- An IMPORTANT finding needs a code path and a repro that was run. Name the file `crates/gui/tests/poc_<tag>.rs` and delete it before you reply.
- Narrow runs only, each plain and with `GUI_COLD_CHECK=1`:
  - `cargo test -p gui --test bind_count --test layer_policy --test text_input_mode`;
  - `cargo test -p gui --lib binding`.
- Verdict: PASS or FAIL.
