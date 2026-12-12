# TELEMETRY-DATA-LOSS r1, review brief (engine lane: Codex + Claude hunt; later rounds verify only)

**Task:** TELEMETRY-DATA-LOSS, covering issues 901 (the confirmed loss), 900, 902 and 903.
- Canonical sources: `docs/m10/telemetry-data-loss-handoff.md` (the brief and its "Round 1 (engineer)" section),
  `docs/research-2026-12-12-telemetry-data-loss.md`, D310, D322, D326, D327, D328, D330 (data loss only) and
  D388 (scripted-minute bytes).

**Scope:** the uncommitted diff of these paths.
- `crates/gui-telemetry/src/{encode,incidents,measure,rum,spool,testkit,window,worker}.rs`
- `crates/gui-telemetry/src/worker/{conserve,reoffer}.rs` (`reoffer.rs` is new)
- `crates/gui-telemetry/tests/support/field_referee.py`
- the research note and the handoff

## What the engineer reports
- **901, name definitions.** Each definition counts the spooled groups that carry it. A loss after admission takes
  one off the count. Such a loss can be a spool eviction or retirement, a 400/413, the `submit` cut or
  `repair_oversized`. When the count reaches 0, the next window offers the definition again, and only one window
  offers it at a time. A delivered definition is never sent twice. A definition lost with another run's group is
  counted in `dropped.pending_names`, recounted after the close wait.
- **901, RUM views.** Each view counts its admitted snapshots. When the last one is lost, the view is snapshotted
  again and travels with its next action (D327).
- **900.** The daily ledger never moves back to an earlier day. A worker whose clock is stale charges the ledger's
  day.
- **902.** Recorder incidents wait for `send()` and are admitted at D326 tier 3, with their RUM-error twin.
- **903.**
  - Item 1 is closed: D328(7) allows 3 encodes, and every frame left out is counted in `frames_unsent`.
  - Item 2 is fixed: incidents are trimmed by encoded blob size.
  - Item 3 is fixed: `field_referee.py` rejects padded varints. `tools/field_profile.py` is filed as #1079.
  - Item 4 is fixed: a Rust round trip covers u64 wrap and 256/255 entries. Present members are covered by
    `tests/send.rs`.
- **Referee.** The conserve generator now names pages over time and runs the real admission path. It decodes with
  the independent Python decoder. Every page an arrived frame uses must be defined by an arrived log, or counted in
  `pending_names`. The broken variant "forget lost definitions" is caught.
- **Measures.**
  - `measure::` passes 6/6 in release.
  - The scripted-minute bytes went down on purpose: Idle 89,948 → 88,278, Scrolling 387,651 → 383,556, App Data
    471,356 → 466,066. The engineer's reason: the harness never admits, so before the fix every window repeated all
    names. Production is said to be unchanged.
- **Filed as #1078 (POST-RELEASE, systemic).** In the default parallel test runner, about 1 run in 4 has a
  failure. The cause is that a process spawned on another thread briefly holds the spool's file locks. Admission
  is then refused, and the logs are counted as dropped over the cap. This is a real data-loss path.

## Hunt for
1. **Is 901 closed on every loss path?**
   - Find any loss after admission that does not take one off the count. Look at: a crash or restart between
     admission and send, with the ledger in memory only (does a restarted worker re-offer?), a retry that later
     succeeds after a decrement (double offer), a group split across batches, and the close wait.
   - Can the count go negative, or wrap?
   - Can a definition be offered twice while both carrying groups are alive?
2. **Is anything sent twice or never?**
   - A delivered definition must never be re-sent.
   - A view re-snapshot must never pair with the wrong action, and must never orphan an action (D327).
3. **900 across two Spools of one directory.** Run the original repro. Also check a clock that jumps forward and
   then back.
4. **902 ordering.** Is D326's order kept under cap pressure on the same wake? Can incidents now be lost at exit,
   if `send()` never runs after they wait?
5. **#1078.**
   - Is it really pre-existing? Does this task make it worse, for example with more lock attempts per wake?
   - Should it be fixed in this task instead of filed? It is data loss in the same spool area.
   - Give a code path and a repro.
6. **Measures.** Is the reason for the byte drop right? Does production admission really follow each close, so that
   production bytes are unchanged? Does D388's exact gate need performance-dx-lead to restate it?
7. **Referee independence (class 11).** Does the Python decoder share no code with the encoder? Is the broken
   variant test-only?

## Rules
- Read-only.
- Put repro tests only in your own file: Codex `crates/gui-telemetry/tests/poc_tdl_codex.rs`, Claude
  `crates/gui-telemetry/tests/repro_tdl_claude.rs`. Delete it afterwards.
- No git writes, no /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=TELEMETRY-DATA-LOSS`. Run filtered tests only.
- An IMPORTANT finding needs a code path and a repro that was run. Without a run repro, it is PLAUSIBLE.
- Another engineer (L2F-GATES: `crates/gui/src/layout/engine`, `typed_layout.rs`) may be editing at the same time.
  Ignore those files.
- Verdict: PASS or FAIL, with findings.
