# FIELD-REPLAY r2: fix brief (orchestrator, 2026-11-30)

Both r1 reviews FAIL:
- Codex: `docs/m10/field-replay-r1-codex.md`.
- Claude: copied below.

This is an engine-lane task, cap 3, now in round 2. Fix each item at its root, and give each fix a test that fails
without it. Two new failure classes, 23 and 24, are in `docs/failure-classes.md`. Several findings share one root,
the replay's target and ordering rule (items R1 and R2), so fix that rule once.

## IMPORTANT

**R1. The incident target and its place in the timed stream** (class 24; Codex 1 and Claude I1).
- Problems:
  - `Driver::new` (`field/replay.rs:111-139`) targets the first incident line. An ordinary startup `hang` (any frame
    over 50 ms, common on a first frame) comes before the panic, so replay chases the hang and reports Diverged.
  - The acceptance tests hide this by stripping hang lines (`tests/field_replay.rs:87-90`, `:282-285`).
  - For a timed log, `finish` (`:262`) accepts an empty queue as Clean, or matches a panic that a later input
    triggered by moving the clock.
- Rules:
  - Timing incidents (hang, slow-input, frame budget) are machine-dependent observations: replay never targets
    them, and never fails because they are present or absent.
  - The target is the reported deterministic incident (panic, fault, duplicate-key, …). Each expectation is
    bound to its recorded position: frame and the input sequence number.
  - A timed incident is checked after the clock advances to its recorded time, before the next input is applied.
  - A later input never satisfies an earlier expectation.
- Tests:
  - Remove the hang-stripping from the acceptance tests. They must pass with the hang lines in.
  - Codex's two probes: a 50 ms timer panic with a move at 51 ms, and an incident at 5 ms followed by a move at 51 ms.
  - Add incident boundaries as generator steps (timers before the next input and after the last grant), as Codex
    asks.

**R2. A damaged incident line is accepted as Clean** (Codex 2).
- `input_log.rs:396` keeps an incident as raw text, and `field/replay.rs:130` skips it when the frame is missing or
  the signature is invalid.
- Rule: a malformed or partial record is a parse error that names its source line, never a skipped expectation.
- Test: `5 incident panic deadbeef` gives a parse diagnostic.

**R3. An env mismatch refuses to run** (Claude I2).
- `field/replay.rs:383-387` returns an error before setup on any `env` difference (fonts, `LANG`), so a generated
  test can only turn Clean on the machine that recorded it.
- Rule (ADR-0040): "env differs" is a cause attached to a divergence, never a refusal.
  - Replay runs anyway.
  - If it diverges, the report says the env differed.
  - If it is Clean, it is Clean.
- Test: a fixed, text-free app with an `env` line from another machine gives Clean, and an exported `.log` with a
  foreign `env` still runs.

**R4. `gui::random` in a spawned job ignores the header seed** (class 23; Claude I3).
- Code path:
  - Replay seeds only its UI thread (`field/replay.rs:360,372`).
  - Job threads start from the replay process's own origin (`random.rs:24-28`, `port.rs:394`).
- Rule: the replayed seed, epoch and clock origin are process-wide for the replay. Every thread that reads them
  gets the replayed value, by the same mechanism the live run uses (the process origin), not a per-thread patch.
- Test: two replays of one log in two processes give identical job draws, matching the live draws.

**R5. Replay of a session whose handler never returns has no bound** (class 22; issue 140, pulled back from F3).
- `execute` joins the replay thread with no timeout (`replay.rs:339-351`), and the minimizer's child runs wait with
  no timeout (`:565-590`).
- Rule: replay and each ddmin trial have a deadline derived from the recorded duration plus a margin.
  - A hung replay reports `Hung { frame }`, a distinct outcome.
  - A ddmin trial that hangs counts as not reproduced.
- Test: a session with a handler that never returns ends within the deadline, plain and cold.

**R6. Triage** (`tools/field.py`; Codex 3 and 4, Claude I4).
- (a) `rows()` drops earlier rows, including a hand-set `fixed`, when a run has other directories. Merge with
  the previous table and never drop a row.
- (b) Build order is inferred from session time, so an old v1 run after a v2 fix reads as `regressed`, and
  fractional seconds are lost. `regressed` needs evidence that the build follows the fix: a build or version order
  recorded with the fix, or a commit order. With no such evidence, say `seen-again`, not `regressed`.
- (c) When every retained report is unreplayable (`truncated`, `lossy`, …), the status stays unreplayable rather
  than `new`.
- Selftest cases for each.

## Also fix (test strength)

- **Issue 141.** The real-clock acceptance test diverges through an `Arc<OnceLock>` that live and replay share,
  not through the clock read. Make the divergence come from the clock read alone (class 11).
- **Issue 142.** The 2,000-line ddmin fixture puts all the noise after the trigger. Interleave noise before,
  between and after the 3 trigger events.
- **The mail timeout.** Test the elapsed timeout for an existing but silent sender, not only an absent mailbox.
- **The generated test.** Verify red and green against a recorded commit if you can do it without switching
  commits (for example a fixture recorded from the parent commit's behaviour). Otherwise, state the limit.

## Rules

- AGENTS.md "Principles" applies.
- K6 r3 is working beside you (shadcn select). S9B holds the style files.
- Edit only with file edit tools; never `/tmp`. Format only your own files.
- Test only what you changed, plain and with `GUI_COLD_CHECK=1`. Then run `python3 tools/field.py selftest`,
  `python3 tools/score.py` and `tools/check.sh`.
- Resolve issues 140, 141 and 142 with `guard.py resolve`.
- Do not commit. Write `docs/m10/field-replay-r2-report.md`: for each item, the root cause, the test (red before,
  green after) and the result. Then reply in a few lines.

---

## Claude r1 review (reviewer subagent, copied here)

**FAIL.** Acceptance tests pass, but two of them only because the logs were edited (hang lines stripped, no
`env` line).

- **I1 (architectural).** A startup hang stops a panic from reproducing.
  - Code path: `replay.rs:119-139`, `:418` and `:266-282`.
  - Control: `Reproduced { line: 9 }`. With a hang line inserted: `Diverged { frame: 1, line: 6, why: "expected
    incident 0123…, got Some(\"4502…\")" }`.
- **I2 (architectural).** An env mismatch refuses to run (`replay.rs:383-387`; fingerprint in
  `field.rs:140-167`). With a foreign env, a text-free fixed app gives `Diverged { frame: 0, line: 0, why: "env
  differs: fonts or locale" }`.
- **I3 (systemic).** A job's `gui::random` ignores the header seed (`random.rs:24-28`, `field.rs:381`,
  `replay.rs:360,372`, `port.rs:394`). Plain gives job `faf99c6d…` and cold gives job `306d2151…`, while live
  gives `e220a839…` on every thread.
- **I4 (minor).** Triage drops earlier rows, so `regressed` never fires (`field.py:82-116`, `:145-147`).
- **NIT.** `finish` gives Clean for a hang that does not recur on a faster machine. R1 makes timing incidents
  non-targets.
- **NIT.** The ordering audit only lists files; it cannot catch a traversal bug.
- Issue 138 to F4 is right: the map in question is torn down after the outcome is decided.
