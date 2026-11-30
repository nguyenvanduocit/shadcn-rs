# Architect: SLICE r2 F3 (issue 122), the referee for failure class 18

Decision: [ADR-0041](../adr/0041-a-cold-frame-rebuilds-every-mount-with-its-state-adopted.md) (amends 0026/0028
"What a cold frame runs"). The engineer was right that ADR-0026 forbade running a live body in a cold frame; its
reason ("from nothing gives another program") is answered by adopting the live state, so the rule changes.

**Rule.** A cold frame mounts every instance (old setup or run-once body) and every control row (branch/row view)
again inside the fork, each in a cold scope under its parent's cold scope. Mutable sources and ids it makes are
*adopted* from the live mount's setup ledger by position and creation site, so state is the live state and every
derivation (captured colours, row closures, provided context) is fresh. A captured value whose source changed then
differs in frame, scene or a11y. Neither (a) alone (false mismatch on every moved state) nor (b) alone (misses
`get_untracked`, legacy setups, row builders; not output-based) delivers this.

## SLICE r2 implements now (debug builds only; release untouched)
1. `crates/gui/src/component/ledger.rs` (new): `Ledger` = `Vec<Entry { kind: Source | Id(&IdKind), site, live }>`,
   a thread-local stack with `Record` and `Adopt { cursor }` modes. Recorded only while the thread's cold check is on.
2. `crates/gui/src/component.rs`: `Instance` keeps its ledger; the live setup path records. `ColdFrame::begin` marks
   every instance for rebuild; in a cold frame `expand` runs `Mount::setup` of the matched description in a fresh
   scope (slot's scope swapped under the tree undo log) in `Adopt` mode, replacing the `store_cold` + render branch
   at :748-751. Frozen subtrees and held faults keep their output. End of setup with entries left, or a site
   mismatch: `Mismatch::Layout`-class report "instance `<name>` made its state in another order: live `<site>`, cold
   `<site>`". No ledger (mounted before the check): render again, counted; scenarios assert the count is 0.
3. Control rows (`crates/gui/src/component/` control code): a live row's view runs again in the fork the same way;
   under a typed container the saved slot list becomes the assertion on the rebuilt view's slot kinds.
4. Hooks, through the engineering-manager (FIELD-REC holds `engine.rs` and `reactive/runtime.rs`; `signal.rs` is
   unclaimed): `Signal::create` consults the ledger (record; or return the live id, drop `value`, check the site);
   a write to an adopted signal during a rebuilt setup is dropped; `engine::unique_id_in` records or returns the
   live id. About 30 lines, all `cfg(debug_assertions)`.
5. A setup that reaches a site that cannot answer in a fork drops the sample (ADR-0028). If a slice body hits one,
   stop and ask; do not add a skip.

## Acceptance (tests in the slice's test files; each red before its code)
- **Referee proof:** the select scheme-switch scenario under `GUI_COLD_CHECK=1` fails with a frame/scene mismatch
  before F2 and passes after F2. Same for the combobox rows (command.rs) before and after their fix.
- **Broken variants caught:** after F2, a test-only component that keeps `theme()` colour as a plain value, and one
  that captures a signal through `get_untracked`, each fails the cold check after a write; reverted, they pass.
- **No false positive from state:** open the select, choose under a default (uncontrolled) model, move the
  highlight, switch a tab, then check: passes. Disable adoption (test hook) and the same scenario fails, showing
  adoption is load-bearing.
- **Order check:** a body that makes a signal only when a captured flag is set, flag changed, fails with the named
  "another order" mismatch.
- **Generator edit:** the structure-and-identity seeded generator gains a step that writes a provided (context)
  signal its generated bodies read; every step still matches the cold rebuild.
- Classes 18 and 19 tests per `docs/failure-classes.md`; `process_state` registers the ledger (CLOSURES/fork policy).
- Consult performance-dx-lead if `primitives/tests/laid_out_alloc.rs` or any debug allocation count moves (it
  should not: no ledger unless the check is on).

## Waits for K8
- The render-again fallback for ledger-less instances and the old `Mount::update` cold branch, with the old path.
- The ADR-0026 body-read report (locator, names the read): unbuilt; scheduling is the PM's/EM's, not a SLICE gate.
- Known gap (ADR-0041 "Revisit"): a value captured into state (`Signal::new(theme().x)`) is adopted, not caught.
