# REPLAY-HEAP r2 brief

This is round 2 of 3 in the engine lane. The reviewers only verify this round.

Round 1 verdicts:
- Codex: FAIL, one IMPORTANT finding. See `docs/m10/review-replay-heap-r1-codex.md`.
- Claude: PASS, with one NIT (N1). See `docs/m10/review-replay-heap-r1-claude.md`.

## 1. Replay must reproduce the live dispatch outcome, not just the frame number (Codex IMPORTANT)

**What live does.** The live timeline keeps at most 64 presentations (`compositor/mod.rs` ~1361). When a producer timestamp is older than the retained window, `seen_at` returns the last evicted frame number. The field recorder logs that number. `timeline.resolve` then returns `Shown::Gone`, and `Pipeline::dispatch_shown` drops the positional press (`window.rs` ~938, `app.rs` ~788).

**What replay does.** Replay keeps that frame alive, because the backward pass treats the number as a read. It then dispatches into it, so a late press that live dropped runs a click handler in replay. The old all-frames map had the same mismatch, but this task owns the retention rule, so it owns the fix.

**Rule.** Replay resolves a recorded frame number exactly as the live timeline did at that point in the log. Use one source of truth: the replay compositor applies the same retention window and eviction as the live `Timeline`, by sharing the type or the function, not by keeping a copy of the constant. A frame live had evicted resolves to `Gone`, and the input is dropped as it was live. The heap bound then follows from the live window as well as from last-read, so keep whichever releases earlier.

**Test (red on r1).** Port the reviewer's repro as a permanent test:
- 100 presentations at 1 ms, then `seen 36`, `move`, `down`, `up` on a 100×100 button.
- Replay must give 0 clicks, as live does, plain and cold.

Also fix the late-input fixture (`field_replay.rs` ~84), which now expects clicks on a committed frame after 98 intervening draws. Judge it by what live dispatch does. The live recorder comparison is the referee.

## 2. The unexplained flaky failure

The mixed live recorder comparison failed once on its first plain run, then passed. Find the cause:
- Run it in a filtered loop of at least 30 runs, plain and cold.
- If it reproduces, it is a determinism bug. Fix it or file it with the evidence.
- If it does not reproduce in 30 runs, record the loop result in the handoff.

## 3. N1: make an early release loud

Add a debug assertion: a routed `Seen::Frame(n)` that live resolved to a frame must still be in `frames`. A miss is a fault, not a silent fallback to `s.shown()` (failure class 11).

## Rules

- Use filtered tests only, plain and cold, with `SHADCN_RS_AGENT=REPLAY-HEAP`.
- Run the scoped `check.sh`.
- Claim any extra file before touching it, for example `compositor/mod.rs` if the timeline type is shared.
- Add an "r2" section to `docs/m10/replay-heap-handoff.md`.
