# FIELD-REC r2: fix brief (orchestrator, 2026-11-30)

Both r1 reviews are FAIL. The Codex review is `docs/m10/field-rec-r1-codex.md`; the Claude review is in this
brief. This is an engine-lane task, cap 3, now in round 2. Fix each item at its root, and give each fix a test
that fails without it.

## IMPORTANT (all must be fixed)

**C1 (Codex).** A cleanup panic that is caught changes the primary panic's signature.
The repro and code path are in the Codex report, §1. Rule: the signature belongs to the first panic of the turn.
A later panic, caught during unwind or cleanup, never overwrites it. Claude's P2 (a stale hook record gives the
wrong location, `turn.rs:604`) is the same root, so fix both in one place.

**C2 (Codex).** The build header can create a phantom incident: an app named `incident` makes reconciliation
count its header. Rule: the parser reads a line kind from its fixed position. It never matches a token anywhere
in the line, and user-supplied strings (app name, build, version) are quoted or escaped so they cannot form a
token.

**C3 (Codex).** Queued input can overtake the focus-time settings record. Rule: a record's place in the log
follows the order in which the UI consumed it, not the order it was enqueued, so replay sees the same order.
If that needs the single-writer order of ADR-0033, use it; do not add a second sequencer.

**L1 (Claude I1).** Retention deletes the only report of a rare signature.
- Where: `field.rs:437-457` `Index::retained` skips a session if *any* of its signatures already has 2 kept
  sessions.
- Rule (ADR-0040): keep a session while *any* of its signatures has fewer than 2 kept sessions.
- Test: 1 panic+hang session followed by 2 hang sessions keeps the panic report.

**L2 (Claude I2).** The `slow-input` budget is 50 µs, about 1000 times below the signature's 50 ms bucket.
- Where: `field.rs:747` `HOP_BUDGET`. Ordinary clicks record 5–14 incidents per session.
- Fix: set the threshold in the unit the ADR's "Cost budget" and the signature buckets use.
- Test: an idle app with 120 move/down/up bursts records 0 `slow-input` incidents.

**L3 (Claude I3).** With field on, closing an app waits without bound for a busy UI thread.
- Where: `window.rs:923-928` `finish_field` calls `ui.join()` with no bound. A 3 s handler delays the drop by
  2.7 s; with field off it takes 17 µs.
- Rule: shutdown never waits on user code. Give the recorder a bounded wait, write the trailer from the
  recorder thread (or mark the session `cut`), and do not join the UI thread unboundedly.
- Test: the drop is under 100 ms while a 3 s handler runs.

## Also fix (cheap, and they protect the triage data)

- **P1. Incident flood.** A repeated incident (`duplicate-key` every commit, `hang` every frame) floods the file
  and uses up the incident reserve. Fix: per session, write an incident line once per signature and then keep
  only a count, as the index already does, so a later panic can never be dropped as `lossy`. Test: 1,000
  duplicate-key commits, then a panic, and the panic line is present.
- **Machine-independent signatures.** Panic `location` paths are absolute (the home directory, the cargo
  registry), so one bug built on two machines gets two signatures. Fix: strip to a path relative to the crate
  or workspace. Test: two different prefixes give the same signature.
- **Paste redaction.** Paste is redacted on the UI thread (`field::paste`), not on the recorder thread as the
  ADR says. Move it, and add paste and `Key::Dead` to the redaction referee.
- **Allocation test.** Make the allocation test drive the live path (`ui_loop` and `Live::frame`), not only the
  `field::*` no-ops. Also assert that no `gui input log` thread exists with field off (the acceptance wording).
- **Digest test.** Make the FIELD-3 mutant an engine variant that skips a layout write, as the acceptance says,
  rather than an app that skips a signal write.
- **P4.** In the frame of a panic, compute the digest with the real a11y node count.

## File, don't fix (record with `guard.py issue FIELD-REC <owner> <class> "<text>"`)

- P3: the `env` line hashes every font directory before the first `recv`. Move it after startup, or file it to
  FIELD-REPLAY if that is larger.
- `reconcile` reads abandoned `.active` files (up to 32 MB each) on the platform thread before the window shows.
  File to FIELD-REPLAY, which will own the reading side.
- A disk-full error or the app's own `process::exit` records a false `abort`. File it as minor to FIELD-REPLAY.

## Rules

- AGENTS.md "Principles" applies. The new failure classes 20–22 are in `docs/failure-classes.md`.
- Your claim stands. Other agents are working beside you: SLICE r2 (component*, element, members, layout, list,
  lib.rs, primitives, shadcn) and S9B (style files).
- Edit files only with file edit tools, never `/tmp`. Format only your own files.
- Test only what changed, plain and with `GUI_COLD_CHECK=1`, then run `tools/check.sh`.
- Do not commit. Write `docs/m10/field-rec-r2-report.md`: for each item, the root cause, the test (red before,
  green after) and the result. Then reply in a few lines.
