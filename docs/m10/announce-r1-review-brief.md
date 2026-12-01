# ANNOUNCE round 1: review brief (engine lane, cap 3; this round hunts)

## Read first

- D160 in `docs/decisions.tsv`;
- `docs/m10/announce-r1-brief.md`;
- `docs/m10/announce-r1-report.md`;
- `docs/research-2026-12-01-announce.md`;
- the diff: `git diff crates/gui/src/access.rs crates/gui/src/app.rs`, plus the new `crates/gui/src/access/announcement.rs` and `access/tests.rs`.

Other tasks are editing other files at the same time. Review only these.

## Check

1. **Lifetime.**
   - Dropping the handle or disposing the owning scope withdraws the announcement, including disposal mid-flight before publication. Nothing then speaks.
   - A late write after disposal does nothing.
   - A panic in the owning scope leaves no orphan child.
2. **Identity and speech.**
   - Each `announce` gives one AccessKit child with a fresh id, and the id stays stable until withdrawal.
   - Two identical texts in a row are both announced.
   - Nothing is re-added on re-render, so there is no duplicate speech.
   - The order is the call order.
   - Politeness: Polite and Assertive go to the right region.
   - The regions exist in the initial tree.
3. **Windows and worlds.**
   - Each window has its own queue.
   - A cold or forked frame never announces and never changes the live queue.
   - Replay is deterministic: ids and timeouts come from `gui::clock`.
4. **Cost.**
   - No layout or paint node, no scope and no signal per announcement.
   - No per-frame work while idle.
   - Access deltas carry only what changed (ADR-0021).
5. **Tests.** The red tests fail without the change. The access generator's referee is independent. The broken variant is real.

## Rules

- Source is read-only.
- PoC files are named `crates/gui/tests/poc_<tag>.rs` for Codex and `repro_<tag>.rs` for Claude. Create them only with Write/Edit, and delete them before replying.
- Run `cargo test --locked -p gui --lib access`, plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a repro that was run.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/announce-r1-codex.md`.
