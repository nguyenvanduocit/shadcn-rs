# REPLAY-DOCS review, Claude (r1, run on the round-2 tree)

**Verdict: FIX.**

The focus-repaint divergence from issue 292 is fixed, and so are the setup-timer and presentation-hover divergences that round 2 addressed. But input handlers still replay at the wrong time: a recorded click that arms a timer still diverges in about half of ordinary runs, without any slow code.

## IMPORTANT

### 1. Replay runs an input handler at the event's stamp; live runs it when the UI thread handles it (systemic)

- **Root cause:** replay takes the time of each UI turn from the producer's stamp on the log line. Live code reads the clock when the UI thread actually runs that turn. Round 2 fixed this for setup (`setup-ns`) and for idle hover (`obs hover`) only. Input events still use the stamp, and mail very likely does too.
- **Code path:**
  1. Live: the event is stamped when it is sent or forwarded. The line is written when the UI consumes the `ToUi::Record` (`crates/gui/src/window.rs:973` → `crates/gui/src/field.rs` `record`).
  2. Live: the handler runs later from `ui_loop` (`window.rs`, `handler.input(...)`), after earlier queued work. Inside it, `clock::after` sets the due time from `current()`, which is real time then (`clock.rs`, `current` and `after`).
  3. Replay: the `Line::Event` arm calls `advance(s, e.at)` (`crates/gui/src/compositor/replay.rs:1482-1485`). `Scenario::advance_replay` skips any time before the current clock (`app.rs:2734`). So the handler runs at `max(stamp, previous line)`, and the timer it arms falls due earlier than it did live.
  4. Replay: the next `obs grant` line advances to its own stamp, which is earlier than live (`replay.rs`, Grant arm). That drains the early timer (`clock.rs` `advance_with`) before the frame is built, so the frame's digest differs.
- **Repro:** a temporary `crates/gui/tests/repro_replay_handled.rs`, written with Write and now deleted.
  - Setup: an offscreen field capture at a 16 ms interval. Pointer move, then two clicks sent back to back.
  - Click 1 can optionally block for `SLOW_MS`.
  - Click 2 starts a 400 ms border transition, so frames keep coming, and arms `clock::after(40 ms)`. That timer shows a child.
  - The test cuts the live log at its last `obs frame` line, replays it with `gui::field::replay`, and expects `Replayed::Clean`.

  Key part:
  ```rust
  .on_click(move |_| {
      let n = count.get() + 1; count.set(n); clicks.set(n);
      if n == 1 { std::thread::sleep(Duration::from_millis(slow_ms())); }
      else { gui::clock::after(Duration::from_millis(40), move || expanded.set(true)); }
  })
  .child(gui::component::show(move || expanded.get(), || div().size(20.0)))
  .into_element()
  .restyle(move |style| style.when(clicks.get() >= 2, |s| s.border_color(gui::Color::BLACK)))
  ```
- **Command:** `[GUI_COLD_CHECK=0|1] [SLOW_MS=0] ROUNDS=4 SHADCN_RS_AGENT=REPLAY-REVIEW-CLAUDE cargo test -q -p gui --test repro_replay_handled --locked -- --nocapture`
- **Output with click 1 blocking 60 ms** (an ordinary slow handler):
  ```
  click 2 handled at 502.812291ms      (live)
  timer ran at 545.628ms               (live)
  click 2 handled at 304.128541ms      (replay; the obs hover line's time, events stamped ~300)
  timer ran at 344.128541ms            (replay)
  round 0: Diverged { frame: 3, line: 32, why: "expected frame 3 digest 4cbe94fda788f907, got frame 3 digest 2ccf0b3bfcea4600" }
  GUI_COLD_CHECK=0: clean 0/4    GUI_COLD_CHECK=1: clean 0/4
  ```
  The log shows the order: `290.083 obs hover 2` comes before the `289.79–289.97 move/down/up/down/up` lines, then `290.452 obs grant`, `496.6 obs frame 2`, `498.5 obs grant`, `500.25 obs frame 3`. Live frame 3 has no child; replay's has one.
- **Output with `SLOW_MS=0`** (no slow code; only the normal ~1–10 ms queue latency in debug):
  ```
  plain: clean 2/4  (Diverged at frame 5 and frame 6)
  cold:  clean 2/4  (Diverged at frame 4 and frame 8)
  ```
  So an ordinary click that arms a timer while frames are running fails to replay about half the time.
- **Why it is in scope:** issue 292 is classed systemic ("field replay diverges, determinism"), and round 2 accepted the setup-timer instance of this same rule as in scope.
- **Fix direction (one rule, in one place):** each UI turn that consumes a logged line should log the UI's own elapsed sample, the way `field::sample` now does for setup and hover, and replay should install that sample. The alternative is to pin the live clock to the event stamp for the turn, but that changes live timing. The rule covers input events, `obs mail` and `told` events.
- **Generator edit:** the generator writes synthetic logs whose stamps equal their handling times, so it cannot reach this case. It needs a recorded referee in which the UI handles input later than its stamp.
- **Process:** this repeats the class of round 1 (Codex's setup timer) as a new instance. Under the review rule it should go to the architect rather than into another fix round.

## PLAUSIBLE

1. **Grant consumed late (same root cause, not run).** The Grant arm advances to the render thread's grant stamp (`replay.rs`, Grant arm). Live, the UI runs due timers in `idle` before it takes the `Begin` message. A timer due between the grant's stamp and the UI handling it runs before the frame live but after it in replay.
2. **Telemetry now changes live behaviour (observer effect).** Telemetry is on by default for every `shadcn::run` app (D281), so `field::enabled()` is usually true. That makes live behaviour depend on whether telemetry is on:
   - Hover convergence moves from the end of the frame to the next idle turn (`app.rs:2182`, `hover_inline = !crate::field::enabled()`), and it can wait on `hover_ready` until the draw record is consumed (`field.rs` `hover_ready`).
   - App setup runs on a single pinned elapsed sample (`app.rs:2464`, `field::sample(Line::Setup)` for the whole of `Pipeline::made`). A timer armed late in a long setup now falls due earlier than with telemetry off.

   These shifts are small and deliberate, but they break "live must not change". I did not show a visible difference.

## NIT

1. `hover_as_logged` is keyed off the presence of `setup-ns` (`replay.rs:1405-1412`), which ties two separate capture features together. A dedicated header flag would be clearer.
2. The generator `generated_recorded_turns_keep_the_last_granted_frame_time` is a sound referee: its expected values come from the generated parameters, and Codex showed a deliberately broken clock fails it. But it only covers synthetic logs where stamp equals handling time, which is the case finding 1 is about.

## Confirmed

All passed plain and with `GUI_COLD_CHECK=1` on the current tree:
- `form_replay_waits_for_presented_focus_and_text`, 12 seeds (`ITERATIONS=12`).
- `setup_timer_keeps_its_delay_after_a_late_window_start`.
- `presentation_hover_starts_its_timer_at_the_ui_turn`.
- The lib generator `field::replay::tests::generated_recorded_turns_keep_the_last_granted_frame_time`.

Also confirmed:
- **Round-1 path:** the clock split keeps the frame sample at the last grant (`clock.rs` `advance_recorded`/`set_elapsed`). The live writers of the frame time are only `app.rs:1260` and the test-only cold pose.
- **Time source:** no new app-visible time source. `field::sample` reads `Instant::now()` inside the engine only.
- **No panics:** the new replay paths return `Err` or `Invalid` (`"hover frame {n} was not drawn"`, `"invalid setup time"`).
- **Hover sample restore:** `ElapsedSample` restores the previous value on drop, including during unwind.

## Failure classes probed

- 1, panic part-way: the hover callback under `ElapsedSample`.
- 11, a referee that shares the path it checks: the generator.
- 12, check or cold work touching live work: `ELAPSED` and `FRAME_TIME` are both fork-local.
- 23, replayed state installed on one thread: the setup origin is published through `Origins`.
- 24, a target chosen by position: the hover lookup by frame number.
- 25, a budget spent on a queue: this is the latency behind finding 1.

**Proposed new class: "A recorded time that is not the time the recorded work read."** The question: for each logged turn, does replay install the time the live consumer read when it ran the work, or the producer's stamp or a neighbouring line's time? Examples: this finding (an input handler run at the event stamp rather than at UI handling time), plus Codex's round-1 setup timer and the presentation hover.

## Housekeeping

- The repro file `crates/gui/tests/repro_replay_handled.rs` is deleted; no `repro_*` files remain under `crates/gui/tests`.
- The build volume `/Volumes/Build` was nearly full: 180–229 MiB free, and one compile failed with ENOSPC before a retry worked.
- I did not file any out-of-scope issues.

## Round 3 (verify only): PASS

PLAUSIBLE 2 FIXED: live setup always runs on one pinned elapsed sample (`app.rs` around `Pipeline::made`, `field::sample`
pins regardless of a sender) and live hover converges only in the idle turn (`hover_inline = false` on `Live::frame`).
The two new telemetry-off tests assert `!field::enabled()` and pass plain and cold; the four earlier tests pass plain and
cold (`form_replay_waits_for_presented_focus_and_text` 12 seeds each). IMPORTANT 1 and PLAUSIBLE 1 belong to
REPLAY-TURN (D289, issue 810).

PLAUSIBLE (not reproduced, filed for REPLAY-TURN): `live_hover_converges_in_idle_without_telemetry` panicked once in 20
runs on "the timeline goes forward" when it shared a process with a replay — the test feeds `clock::current_nanos()` into
`target.begin` while a replay's process-wide origins can move it. NIT: `clock::current()` prefers `sampled` over
`scripted`; no current caller drives `Live` on a scripted clock.
