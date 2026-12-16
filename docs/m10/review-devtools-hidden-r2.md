# DEVTOOLS-HIDDEN review r2 (confirm only, 2026-12-16)

Scope: the round-1 findings of [Codex](review-devtools-hidden-r1-codex.md) and [Claude](review-devtools-hidden-r1-claude.md)
on ADR-0056. Reviewer: Codex (`codex exec -s read-only`), confirm only. Verdict: **pass**, all four confirmed fixed,
nothing introduced, no new NITs.

| Finding | Fix (`crates/gui/src/compositor/thread.rs`) | Test, failing before its fix | Codex r2 |
|---|---|---|---|
| Codex 1: the late commit comes with `Inspect(false)` and is never drawn | `applied_offscreen` set in the `Commit` handler; `offscreen()` stays true while that commit is undrawn; `offscreen_frame` grants only while inspecting | `a_commit_that_comes_with_the_request_end_is_drawn_offscreen` (before: "the timeline holds commit 2, shows 1") | confirmed fixed |
| Codex 2: an offscreen frame of an occluded, visible window clears what owes its present | `offscreen_unpresented`, set by `offscreen_frame`, cleared at the end of `frame()`; `busy()` reads it once no longer offscreen | `an_offscreen_frame_of_an_occluded_window_is_presented_by_the_probe` (before: the probe presented nothing) | confirmed fixed |
| Codex 3: shown while a capture is held, the capture reads the frame before | `step()` releases held captures after the window's own `frame()` (or `wait_until`), not before | `a_capture_held_when_the_window_is_shown_reads_the_frame_drawing_its_commit` (before: white, commit 1) | confirmed fixed |
| Claude 2: the re-aim after the commit wait had no failing test | test added | `an_offscreen_frame_is_aimed_again_when_the_timing_is_made_afresh_meanwhile` (re-aim disabled: `timing.reserved` None) | confirmed fixed |

Runs: `cargo test -p gui --lib -- compositor_state::thread::tests::` 50 passed; `cargo test -p gui --test
devtools_live` 2 passed. Live (D290): the `docs` example (`--serve`), covered by Finder, `window visible` false
throughout: `click "Avatar"` answered with its frame's report in 0.05 s, `screenshot` wrote the Avatar page in 1.2 s,
then `click "Badge"` and `screenshot` in one script wrote the Badge page.

## Follow-ups (not fixed, filed here)

- The field detectors do not read `PresentRecord::OFFSCREEN` (ADR-0056 §4, accepted there).
- No test of the 1 s `OFFSCREEN_WAIT` running out with input arriving meanwhile, or of a device lost while hidden.
- An offscreen frame whose commit takes most of `OFFSCREEN_WAIT` keeps the present it was aimed at before the wait
  (only a new timing epoch re-aims it), so its target vblank can lie up to 1 s before it was drawn; input handed on
  meanwhile is stamped with the frame before. Harmless for devtools (its acts wait for the frame); a replay detail
  to look at if a replay of a hidden-window session diverges.
- Codex r1 NITs: the wait loop's deadline under a channel that never empties; `devtools_live` checks that the
  screenshot was written, not its pixels.
