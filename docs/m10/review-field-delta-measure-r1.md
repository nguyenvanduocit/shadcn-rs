You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library), uncommitted
working tree. Read AGENTS.md first.

READ-ONLY, except one repro file `crates/gui/tests/poc_fdm_<you>.rs` or `crates/gui-telemetry/tests/poc_fdm_<you>.rs`
(Claude may use `repro_`), deleted when done (it must not stay in the tree); for crate-private repros give the
in-module test in full and mark it "not run: needs private API". No other edits, no git writes, no /tmp, filtered
tests only (never a whole crate). Prefix every cargo command with `SHADCN_RS_AGENT=FIELD-DELTA-MEASURE`. Another
engineer (PLOT-MARK-RADIUS) edits crates/gui/src/chunk and crates/shadcn/src/chart.rs meanwhile.

EVIDENCE: an IMPORTANT finding needs file:line, a repro test in full, and its run output; otherwise PLAUSIBLE.

## Scope
Task FIELD-DELTA-MEASURE (engine lane, telemetry): issues 925 (the send measure is deterministic and judged on a
scripted time model, D388), 927 (a record's window is the session's dense number), 928 (one UI-time judgement,
D389: private outer_sum, public `gui::profile::ui_work_ns`, RULES_VERSION 3, field_profile.py/field.py/README/ADR).
Decisions D300, D310, D388, D389 in docs/decisions.tsv. Brief + results: docs/m10/field-delta-measure-handoff.md.
Files: crates/gui-telemetry/src/{measure,encode,window,lib,incidents}.rs; crates/gui/src/app.rs;
crates/gui/src/layout/engine/{attr,mod}.rs; crates/gui/src/layout/write.rs; crates/gui/src/profile.rs and
profile/{wire,span,pool,record,tests}.rs, wire/turn_tests.rs; docs/api/gui.txt; tools/field.py, field_profile.py,
tools/fixtures/field/*.

## Look for
- **Production behaviour change through the clock unification**: app.rs phase timing now goes through
  `profile::wire::Stamp` and the span clock; attr.rs reads the pass's clock and `Carry` hands it to pool threads. Is
  any time now wrong, zero, double counted or read on the wrong thread in a real (non-scripted) app? Does telemetry
  off cost anything new on the hot path (D300: 0 allocations, 0 locks per frame)?
- **`attr::scripted()` sequencing layout**: is it impossible to set outside the `testing` feature, and can it leak
  across threads/tests (a pool left serial for a later test)? Does `a_pass_leaves_the_pool_only_while_its_clock_is_scripted`
  prove the live path keeps the pool?
- **927 dense window numbers**: reuse after `window_gone` (an old record's number naming a new window), saturation at
  65,534, the 0 = no window case, multi-window ordering.
- **928**: `ui_work_ns(&[u8])` on short/foreign-version bytes returns None, never panics; RULES_VERSION 3 fixtures
  consistent; field_profile.py `ui_total + forgiven` still the whole turn.
- **The measure itself** (class 11, 25): does the scripted model judge real bytes (independent decoder), and is the
  calibration a fair stand-in for the quiet real clock (469 KB vs 453 KB)?
- Library code cannot panic, no unsafe, generic-edge rule; public API snapshot +1 line only.

## Verdict
PASS or FAIL, then `[IMPORTANT|NIT|PLAUSIBLE] file:line — what — repro (run) — fix`. Full report in your final message.
