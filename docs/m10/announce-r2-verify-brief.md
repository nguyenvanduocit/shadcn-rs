# ANNOUNCE round 2: verify only (engine lane, cap 3)

Read first:
- `docs/m10/announce-r2-brief.md`;
- the "Round 2" section of `docs/m10/announce-r1-report.md`;
- D160 in `docs/decisions.tsv`.

Do not hunt for new problems.

## Check

1. **Your round 1 repros.** Rebuild each one from your own round 1 review and mark it FIXED or NOT FIXED, with the observed values.
   - Codex:
     - (1) `scope.run(|| { scope.dispose(); announce("late", Polite) })` publishes nothing, and its handle is inert;
     - (2) 8 polite calls in one update reach the macOS adapter, or the accesskit consumer callback, in call order 0..7.
   - Claude:
     - N1, a late relabel: it does not speak twice, and the chosen rule is enforced;
     - P1, the report: red-first runs and broken-variant runs are there;
     - P2, the generator: its steps cover disposal, `label`, two windows and interleaved tree edits.
2. **Process state.** No process-global map is left. The weak speech link goes through `WindowWork` in `focus.rs`, per world. The `process_state` and `cell_fields` audits pass. The `is_test` fix in `crates/gui/tests/common/sources.rs`:
   - treats `cfg(all(test, ..))` as test;
   - does not treat `cfg(not(test))` or `cfg(any(test, feature))` as test;
   - hides no non-test hit from any audit that uses it.
3. **Burst latency.** One child per region per update, with the rest queued. Each further update comes from the access wake, not from a frame. With N calls queued, the last one is published within N access updates, and no redraw is requested for it.
4. **Snapshots.** Sample 6 of the 60 updated `.snap` files across gui and primitives. Each diff must be exactly the two Log regions (and the +2 node counts), with nothing else changed.
5. **New problems.** Raise a new IMPORTANT finding only if round 2 caused it, with a repro that was run.

Out of scope:
- the trybuild implementor-example drift (filed to API);
- the `node_ref` lines in `access/bound.rs` (K8's);
- `reactive::owner_disposed` in `reactive/mod.rs`, which SNAPSHOT-READ added as requested. Do check that ANNOUNCE uses it correctly.

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/announce-r2-codex.md`. Claude replies in text.
