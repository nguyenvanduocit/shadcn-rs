# ANNOUNCE round 1: Claude review

**Verdict: PASS.** No IMPORTANT findings.

## Process and coverage (minor)

- **P1.** The round report was empty. It has no red-first runs and no run of a broken variant. The referee itself is sound: it judges the real AccessKit consumer tree against a model held only in the test.
- **P2.** The generator is new and standalone, and covers only announce, drop and timeout. It has no steps for owner disposal, `label`, two windows, or view edits interleaved with speech.

## NITs

- **N1.** Calling `label` after the child is published re-sends it, and the macOS adapter speaks the changed label on a live node again (`accesskit/adapters/macos/src/event.rs:300-310`).
- **N2.** If the clock refuses the timer, the entry lives until its handle drops. The handle bounds this.
- **N3.** On a screen-reader reconnect (a full update), live entries up to 7 s old are spoken again.

## Classes probed

1, 2, 3, 19, 4, 8, 11, 12, 13, 15 and 16. None needed a new class.

Repros, each run plain and cold, then deleted:
- A component whose setup announces and then panics speaks nothing.
- Unmounting the owner withdraws a handle the app still holds.
- Closing a window with 30 pending announcements leaves no timer deadline.

## Commands

- `cargo test -p gui --lib access`: 64 of 64 passed, plain and cold.
- `cargo test -p gui --lib announcement`: 6 of 6 passed, plain and cold.
