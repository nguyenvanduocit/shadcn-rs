# REPLAY-TURN review, Claude (r1)

**Verdict: FIX.** There is one IMPORTANT finding: two arms of the UI loop run app code without opening a turn.

The original repro is fixed. I rebuilt `repro_replay_handled` (click 1 optionally slow, click 2 starts a 400 ms transition and arms `after(40 ms)`) and compared the exact live and replay callback times, not only the outcome:
- `SLOW_MS=0`, `ROUNDS=8`: 8/8 clean plain, 8/8 clean with `GUI_COLD_CHECK=1`. The traces matched exactly.
- `SLOW_MS=60`: 4/4 clean in each mode.
- A mail variant (a background sender, a handler that arms `after(25 ms)` while a transition runs): 6/6 clean in each mode, traces equal.

## IMPORTANT

### 1. The Restored and Diverted messages run app code with no turn (class 38; systemic)

**Root cause:** ADR-0050 §3.2 lists `diverted` and `restored` as `ToUi::Record` lines "the UI does no work for". But their arms in `ui_loop` do work. They flush held drag moves into app handlers, and Diverted also takes pulled scroll and a gesture. So the ADR's invariant ("every step of `ui_loop` that can run app code is a turn") does not hold for them.

**Code path:**
1. A drag is in progress. A render-thread panic recovers through `divert` and later `restore` (`compositor/thread.rs:1104`, `:1052`). Moves that arrive in between go straight to the UI. They are held without a turn (`window.rs:826-842`), which is correct.
2. The render thread sends `FromRender::Restored`. Its arm, `window.rs:967-973`, calls `held.flush()` and then `send_move(handler, last)` with no `start_ui_turn`. The drag handler reads an unpinned `clock::current()`, which is real time (`clock.rs:346-352`). No `obs turn` line is written.
3. `FromRender::Diverted` at `window.rs:940-954` has the same gap: `held.flush` → `send_move`, then `take_scroll(pulled)`.
4. Replay: the `Restored` and `Diverted` arms (`compositor/replay.rs:1601-1637`) flush the held moves at whatever turn time was installed last. Live read a different time.
5. Ordering: the `restored` and `diverted` lines are written by `Route::restore` and `Route::divert` (`input_log.rs:2183-2199`) as separate `ToUi::Record` messages. A turn opened in the arm would therefore be logged after the line that replay acts on. The line has to travel inside the message, as §3.2 requires for every other line whose work the UI does.

**Repro:** a temporary `crates/gui/tests/repro_replay_turn_claude.rs`, now deleted. It recorded an offscreen live window with a field config:
- An `on_drag` handler stamps `("drag", clock::current_nanos())` into a trace and toggles a shown child.
- The script sends a move to (20,20), a press, then 240 moves `GAP_US` apart, and calls `Offscreen::panic_render()` at move 60.
- The log is cut at its last `obs frame` line and replayed.

The referee is independent of replay: every live callback time must equal some logged `obs turn` time (the stamps carry ns precision).
```rust
let turns: BTreeSet<u64> = log.lines().filter(|l| l.ends_with(" obs turn")).filter_map(line_nanos).collect();
for (name, at) in live.iter().filter(|(_, at)| *at <= last) {
    if !turns.contains(at) { println!("UNLOGGED live {name} read {at} ns, at no obs turn; ..."); }
}
```

**Output** (`GAP_US=150`, `ROUNDS=16`):
```
GUI_COLD_CHECK=0: rounds with a live callback at no logged turn 2/16
GUI_COLD_CHECK=1: rounds with a live callback at no logged turn 8/16
UNLOGGED live drag read 142001167 ns, at no obs turn
  log: 140.785167 move 21 30 | 141.685667 obs commit | 141.735042 obs restored | 142.180250 obs turn
```
The held move "21 30" was flushed by the Restored arm at 142.001167 ms, real time. No turn line covers that read, and replay runs the callback at the last installed turn time instead.

**Why it is in scope:** the acceptance says every UI turn that runs app code logs `obs turn` and reads one pinned sample. The handoff names "renderer recovery during a drag" as outside its verification, but the ADR does not exempt it. Logs that contain a render-thread panic are exactly the incident logs that get replayed.

**Fix direction (one rule):** a Diverted or Restored that flushes a held move or takes a non-empty pull is a turn, by the same condition the held-drag path already uses (`window.rs:827`). Its `diverted` or `restored` line travels inside the message and is written after the turn line. Remove both from §3.2's no-work list. Generator edit: add a seeded drag with a divert and restore to the field generator, with held moves pending at the restore.

## PLAUSIBLE

None beyond the above.

## NIT

1. `field::begin_frame(own_grant)` is now always called with `None` (`window.rs:891`), so its grant branch at `field.rs:1193-1195` is dead.
2. Devtools commands run in `Live::idle` (`app.rs:2466-2475`) inside the pinned idle turn, with no turn line unless a timer or hover ran. Devtools input is not logged at all, so this is not replayable either way.
3. `MailEnded` drops user closures (user `Drop` code) outside any turn. D303 says this message writes no turn line, so it follows the decision.
4. The generator never lets a grant stamp lead its turn. A broken variant that also advanced at grant stamps would therefore go unnoticed. That variant cannot happen with live logs, since a producer stamp always comes no later than the turn that consumes it.

## OUT-OF-SCOPE (filed)

- **Pre-existing, filed with `guard.py issue REPLAY-TURN POST-RELEASE minor`:** replay flushes held drag moves at every `obs diverted` line (`compositor/replay.rs:1601-1604`). Live flushes them only when `FromRender::Diverted` is sent, which happens only when pulled, gesture or returning is set (`compositor/thread.rs:925-931`). During a plain drag, live resamples the moves at the next frame turn instead. In the same repro this showed in 8/8 rounds: the outcome was `Replayed::Clean`, but the drag trace differed (live 346.372584 ms in the frame turn, replay 338.639834 ms at the diverted line). It also hides finding 1 in a replay-trace comparison, which is why the referee above checks the live trace against the log directly.

## Other probes that found nothing

- **Turn coverage:** RoutedInput (held-drag exemption correct, the first move or a pull opens a turn), Frame (timers drained before the grant line, matching replay), handed-on Wheel, Told (focus, resize, chrome, access, quit), Mail, LostAt, idle timers and hover in `Live::idle`, setup in both `UiStart` arms. The record order (turn, then seen and event) matches replay.
- **Panic and re-entry:** `clock::Turn` is a guard that restores the previous sample when dropped, including during unwind. Every arm binds it to a named `_turn` that lives to the end of the arm, and app panics are caught inside `pipeline.turn`.
- **Timer due between a grant's stamp and the frame turn:** covered by the generator's second broken schedule, and live drains in `start_ui_turn` before the frame.
- **D303:** C1 holds (the pin is unconditional). C2 holds (the steady-idle test passes). C3 holds: the carriers drop their `Box`es, the const assert pins both enums at 264 bytes, and I printed `ToUi=264 FromRender=264`. C4: 0 allocations per steady, hover and drag frame, plain and cold. I did not rerun `score.py --measure`. C5: the deadline sites move to `Instant` or `clock::start().elapsed()`. The `devtools::deadline` and `virtual_list` thumb sites deliberately stay on the UI clock.
- **Telemetry on vs off:** the pin and idle-only hover are unconditional. The only gate is `hover_ready`, which ADR §3.5 allows.
- **Generator referee:** the expected `(elapsed, frame)` pairs come from the generated numbers. Both broken schedules (producer stamp substituted for a turn) must change the trace, and they are caught. It passes plain and cold.
- **Task tests:** the 5 named `field_replay` tests and 4 lib tests (the generator, the allocation probe, setup with telemetry off, hover with telemetry off) all pass plain and with `GUI_COLD_CHECK=1`.

## Failure classes probed

- **1, panic part-way:** the Turn guard and app panics inside `pipeline.turn`.
- **2, re-entry:** nested Turns restore the outer sample.
- **11, a referee that shares the path it checks:** the generator and my live-against-log referee are both independent.
- **23, replayed state installed on one thread:** child-process isolation, because replay origins are process-wide.
- **25, a budget spent on a queue:** the turn sample against the producer stamp.
- **26, a second path to one judgement:** the divert-flush mismatch I filed.
- **38:** finding 1.

No new class is needed: finding 1 is class 38, reached through a message kind the ADR mislabelled as doing no UI work.

**Housekeeping:** `crates/gui/tests/repro_replay_turn_claude.rs` is deleted, no `repro_*` files remain in `crates/gui/tests`, and no `target/repro-replay-turn-*` directories are left. The only file I changed is `/Users/firegroup/projects/shadcn-rs/docs/issues.tsv`, through `guard.py issue`.


## Round 2 (verify only)

**Verdict: PASS. I1 is FIXED.**

## I1: FIXED

I rebuilt the round-1 repro in `crates/gui/tests/repro_replay_turn_claude.rs` and deleted it afterwards. It is the drag with `panic_render` at move 60 of 240, moves `GAP_US` apart, and an `on_drag` handler that records `clock::current_nanos()`. The referee requires every live callback time to equal a logged `obs turn` time. Each round also replays the log and compares the full callback trace.

Requested command, `GAP_US=150 ROUNDS=16`:
```
GUI_COLD_CHECK=0: rounds with a live callback at no logged turn 0/16   (round 1: 2/16)
GUI_COLD_CHECK=1: rounds with a live callback at no logged turn 0/16   (round 1: 8/16)
```

In my first run of this command, 4 of 16 plain rounds and 2 of 16 cold rounds still had replay traces different from live. In each one, live read a logged turn 25–90 µs later than the turn replay used, so the referee was still 0/16. `crates/gui/src/field/replay.rs` was modified at 00:19:45, during my session, so that run may have used a binary built before that edit. Every later run on the current tree had equal traces and 0/N unlogged callbacks: 16+16 at the requested command and 24+24 extra rounds plain and cold. That is 0 mismatches in 80 rounds.

The code path is fixed in `window.rs:970-1014`:
- Diverted and Restored now open `held_work_turn` when they flush a held move, and Diverted also when it takes a non-empty pull.
- Their `diverted` and `restored` lines now travel in the message and are written after the turn line.

The permanent test `recovery_drag_callbacks_read_logged_turns` is my round-1 referee: 16 recoveries, log cut at the first frame after `obs restored`. It passes plain and cold.

## Does the generator have a working broken variant? Yes, on the replay side

- `field::replay::tests::generated_recovery_turns_flush_held_drag_moves` runs 8 seeds with a random divert and restore timing.
- Its expected `(position, time)` values come from the generated numbers: the move at 35 at the divert turn, and the move at 65 at the restore turn. They do not come from replay.
- For each handoff, it removes that turn line from the log and asserts the trace changes. It passes plain and cold, so removing either handoff's turn is caught.
- The generator only exercises replay. If live code stopped opening the turn, the catch comes from the live referee `recovery_drag_callbacks_read_logged_turns`, not from the generator.

## Is the original click shape still clean? Yes

`repro_replay_handled` with `SLOW_MS=0` and `ROUNDS=8` was clean in 8/8 rounds plain and 8/8 with `GUI_COLD_CHECK=1`, with exact live and replay trace equality.

## NIT

The live referee does not always catch a regression in a plain run. Before the fix, my referee caught the gap in 2 of 16 plain rounds. At that rate, a 16-attempt plain run would miss a reintroduced gap about 12% of the time; the cold run catches it almost certainly.

## Housekeeping

- The pre-existing divert-flush mismatch I filed in round 1 (`docs/issues.tsv`, task REPLAY-TURN, owner POST-RELEASE) did not appear in the 80 rounds on the current tree. Sending the transition even when its payload is empty appears to fix it, so you can re-check and close that row.
- The repro file is deleted, no `repro_*` files remain in `crates/gui/tests`, and no `target/repro-replay-turn-*` directories are left.
