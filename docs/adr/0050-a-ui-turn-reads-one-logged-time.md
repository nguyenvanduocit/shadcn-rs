# ADR-0050: A UI turn reads one logged time

Status: accepted 2026-12-09 (D289, REPLAY-TURN). The performance conditions are recorded in D303.
Amended 2026-12-10 to cover route handoff, final-sender cleanup and shutdown.
Amends ADR-0040: its boundary table gains a row, the session log goes to format
version 4, and the clock rule in "How replay reproduces" changes. Amends ADR-0015: the UI thread's elapsed clock is
one sample per turn. Design notes: [handoff-replay-docs, "Design step (architect)"](../m10/handoff-replay-docs.md).
Reviews behind it: [Claude r1](../m10/review-replay-docs-r1-claude.md), [Codex r1](../m10/review-replay-docs-r1-codex.md).

## 1. Context

ADR-0040's invariant says that every value the UI thread reads from outside `gui`'s deterministic core comes through
a logged boundary. One read was missing from its table: `gui::clock`'s elapsed time (`clock::current`). A handler
calls `clock::after(d)`, and the deadline is `current() + d`. A timer callback reads `current()`. Live, that read is
the real time at which the UI thread runs the work. Replay installed some other time:

- the producer's stamp on the line (the render or platform thread's `Instant` when the event arrived);
- the previous line's time, when the stamp was earlier than the clock (`Scenario::advance_replay` never goes back);
- the grant's stamp on the render thread, instead of the time the UI took the grant.

The UI handles a line later than its stamp: after earlier queued work, after a slow handler, after an idle turn that
ran timers. So a timer armed by a handler falls due earlier in replay than live. If a grant comes between the two due
times, the frame digest differs. Claude r1 reproduced this with an ordinary click (2/4 clean plain, 2/4 cold, no slow
code). Round 1 (setup timer) and round 2 (presentation hover) were two more instances, each patched separately
(`setup-ns`, `obs hover`). This ADR closes the class, "a recorded time that is not the time the recorded work read".

## 2. Invariant and owner

**Every UI turn reads one elapsed time: the sample taken when the turn starts. The log records that sample before
anything the turn does. Replay moves the UI's elapsed clock only to logged turn samples.**

- A **turn** is one step of `window::ui_loop` that can run app code. This includes app setup, an idle step that runs
  a due timer or converges hover, message handling that can dispatch app work, and cleanup that can run app code
  when a mailbox or window closes.
- **Owner:** `gui::clock` owns the turn sample (`clock::Turn`, a guard). `window::ui_loop` and `app::run` take it,
  once per turn. `gui::field` writes the line. `compositor::replay` installs it.
- The frame clock does not change. `FRAME_TIME` stays the grant's presentation time for a main frame. Between
  frames it stays the last grant's time (round 1 of REPLAY-DOCS).

## 3. Decision

1. **Live: the turn is pinned, telemetry on or off.** At the start of a turn the UI takes `Instant::now()` once.
   `clock::current()` returns that sample until the turn ends. Due timers are drained first, at the sample, so a timer
   callback reads the sample and not its due time. Then the turn's work runs. A delay counts from the start of the
   turn that armed it. This rule replaces "the real time at the call".
   - Engine code that waits or measures a span inside one turn, or compares against another thread's deadline,
     reads real time (`Instant`), not `clock::current()`. One example is `compositor::resize`'s deadline when the
     UI publishes. Clock reads on threads that run no turn (platform, render) are not pinned.
2. **The line rides with its work.** A line whose work the UI does is carried inside the message that does it,
   not in a separate `ToUi::Record` sent before it. That covers an event routed to the UI, its `seen` line, a
   wheel the compositor hands on, `obs mail`, `obs mail-ended`, a route change (`diverted`, `restored`),
   a told event and a grant. The UI writes the line in the turn that
   handles the message, after the turn line. The producer still stamps it with its own `Instant`, and the
   compositor's replay keeps using that stamp for routing, wheel and fling physics and drag resampling.
   `ToUi::Record` stays only for lines the UI does no work for: drawn, committed, settled,
   uncommitted, and a wheel the compositor kept.
3. **The log, format version 4.** A turn writes `<T> obs turn` before its first line and before its first piece of
   app work. T uses the time format every line already uses. The rules for when a turn writes it:
   - Setup is turn 0. Its line is the first body line.
   - A message writes it when it can run app code. A held drag sample or a route change opens a turn when it flushes
     a held move or applies a nonempty scroll pull. A route change with neither still records the route decision.
   - An end notice follows the mailbox's values through the same queue. When the notice releases a handler, dropping
     its captures can run app code and requires a turn. A notice with values still held records the end and defers
     the cleanup to the turn that delivers the last value. Replay uses the logged end notice. A quit turn keeps
     its pin through the window handler's destruction.
   - An idle turn writes it only when it runs a timer or converges hover.
   - The `setup-ns` header line is gone. `obs hover <n|none>` stays, but only as the logged *decision*: which
     presentation the idle turn converged on, a read of the render thread's timeline. Its time comes from its turn.
4. **Replay, version 4.**
   - At `obs turn T`, replay sets elapsed to T and drains the timers due by T, each run at T (`clock::advance_turn`).
   - No other line moves the UI's elapsed clock: not events, mail, told, grant, hover or drawn.
   - A grant still sets the frame clock to its presentation time.
   - Replay's origin is the first turn line, which is read before setup runs.
   - Synthetic logs (no `obs` lines) and non-field compositor logs keep `clock::advance_to`. In a synthetic log the
     stamp *is* the handling time, by construction. It is the schedule in which every turn happens at its stamp
     and every timer at its due time, which is one valid live schedule.
5. **Telemetry changes no rule.** Telemetry may delay *when* the UI sees something, but only by a delay live could
   already have, such as a queue hop. It never changes *what* a turn computes from what it sees. The pin (§3.1) and
   the idle-only hover convergence are therefore unconditional. Gating idle hover on the consumed draw record
   (`field::hover_ready`) is allowed. It only postpones the UI's look at the timeline by the queue hop that brings
   the record, and live with telemetry off can take that same schedule.
6. **Old logs.** A recorded field log of version 3 (it has `obs` lines) is refused with a named reason: "log format 3
   predates UI turn samples; record it again". No release has shipped, so no field logs exist outside development,
   and AGENTS.md rules out backward compatibility. Hand-written and synthetic v3 logs still replay.

## 4. What it removes

- `setup-ns`, `Line::Setup`, `FieldFacts::setup_stamp`, and the setup origin parse.
- `field::sample` and `clock::ElapsedSample`, which become `clock::Turn`, used by every turn.
- `hover_inline` and `hover_as_logged`. Live always converges hover in idle. Version-4 replay always takes hover from
  `obs hover`.
- `clock::advance_recorded`, and the `advance` calls in the Event, Mail, Grant and Hover arms of
  `compositor::replay::play` on the field path.
- The `returning` match on `ToUi::Record(Event | Seen | Mail)` in `ui_loop`. Those lines now travel inside the
  messages it already holds back.

## 5. Alternatives

- **Pin the live clock to the producer's stamp.** Rejected. A timer that the UI ran in an idle turn after the stamp
  would read a later time than a handler that ran after it: the clock would go backwards inside one thread.
  Timer drains would also still need logging, because their position among the messages depends on real time.
- **Log the UI's sample on the separate `Record` line, or pair `Record` with its message by count.** Rejected. An
  idle turn can run between a `Record` and its message. Several producers (render thread, platform thread on the
  straight path, own frames) share the queue. Pairing by count is the mistake our scroll replay made and rr avoids
  (`docs/m10/research-scroll.md:63-70`): the take stream is derived through coalescing and holding, so the counts
  diverge.
- **Run timers at their due time, live and in replay, and log no idle turns.** Rejected. A self-rearming timer
  (caret blink, polling) catches up in a burst after a system sleep, one callback per missed period. Running at the
  turn sample rearms from now.
- **Keep patching per case (`setup-ns`, `obs hover`, then events, mail, told, grant).** Rejected. This is the
  repeated class this step closes. Each patch was a second clock rule.
- **Telemetry-only pinning (round 2).** Rejected by §3.5. Telemetry, on by default (D281), would change live
  behaviour.

## 6. Tradeoffs

- A delay counts from the start of its turn, not from the call. A handler that runs 50 ms and then arms
  `after(10 ms)` fires at the next idle turn. This is the same rule `FRAME_TIME` already follows for a frame: one
  turn, one time.
- Every message turn costs one more log line with telemetry on (§7).
- The message enums the UI handles carry typed recording data. The protocol between render and UI changes
  (ADR-0033's one queue keeps its order).

## 7. Performance (D303)

- UI thread, every turn: one `Instant::now()` and one TLS write. Reads of `clock::current()` use the pinned TLS sample.
  Checking for due timers is unconditional. Recording checks for an installed sender before writing.
- With telemetry on, one more line per message turn, about 20 bytes. Held drag moves are exempt, so hover moves at
  120 Hz add about 2.4 kB/s while moving. That is against ADR-0040's proposed budget of 2 MB per hour of typical use.
  Fallback, if perf-DX rejects the volume: put the sample on the turn's first line as a suffix (`<stamp>+<lag>`).
  The rule stays the same.
- Typed message fields carry the producer stamp and recording data. On macOS arm64, `ToUi` and `FromRender` each
  measure 280 bytes with recovery stamps, 16 bytes above the baseline and within D303's 32-byte growth limit.
  The recording path allocates nothing per steady, hover or drag frame after warm-up, and a steady
  idle second emits no lines. The [REPLAY-TURN handoff](../m10/handoff-replay-turn.md) records the measurements.

## 8. Verification

- **Live recorded referee** (`crates/gui/tests/field_replay.rs`). An offscreen live window records a field log:
  - Click 1's handler blocks 40 ms, an ordinary slow handler. Click 2 is sent right behind it, starts a transition
    so frames keep coming, and arms `clock::after(40 ms)`.
  - Every app callback (setup, handlers, timers) appends `(name, clock::current_nanos())` to a trace.
  - The replay of the cut log must be `Clean`, and its trace must equal the live trace exactly. The live trace is
    what live code read, so it is independent of replay's clock path.
  - **Broken variant:** a replay that ignores `obs turn` and advances at stamps fails on every run, not at 50%. The
    slow handler guarantees the lag.
- **Turn-pin referee with telemetry off.** A live offscreen window with no field config reads `current_nanos()`
  twice in one handler with a 5 ms sleep between, and the same in setup. The reads must be equal. **Broken variant:**
  pin only when `field::enabled()`.
- **Generator** (`field::replay::tests`, extend `generated_recorded_turns_keep_the_last_granted_frame_time`). Seeded
  version-4 logs:
  - turn samples lag their stamps by a random, nondecreasing amount;
  - tick turns are interleaved;
  - one timer falls due between an event's stamp and its turn, and one between a grant's stamp and its frame turn
    (PLAUSIBLE 1).
  - Expected `(elapsed, frame)` per callback comes from the generated numbers: a handler reads its turn's T; a timer
    reads the T of the first turn at or after its due time; the frame time is the last grant's presentation time.
  - **Broken variant:** advancing at stamps fails.
- **Failure class 38** (`docs/failure-classes.md`), "A recorded time that is not the time the recorded work read":
  for each logged turn, does replay install the time the live consumer read when it ran the work, or a producer's
  stamp or a neighbouring line's time? The tests above are its tests.

## 9. Files

`crates/gui/src/clock.rs` (`Turn`, `advance_turn`), `window.rs` (`ui_loop` turns, line batches in `ToUi`),
`compositor/mod.rs` and `compositor/thread.rs` (`FromRender` carries the batch; producer sites), `compositor/input_log.rs`
(`Observation::Turn`, version 4, `Forwarding` fills a batch), `field.rs` (turn line), `app.rs` (setup and idle under
`Turn`, no `hover_inline`), `field/replay.rs` (origin, v3 refusal, generator), `compositor/replay.rs` (version-4 arms),
`tests/field_replay.rs`, `docs/failure-classes.md`, and ADR-0040's status line when this is accepted.

## 10. Revisit when

- perf-DX finds the per-turn line over the disk budget. Then switch to the suffix form; the rule does not change.
- A live behaviour needs a time that advances inside one turn: a long-running UI computation with app-visible
  timeouts. It would get an explicit engine API that reads real time and is logged as its own boundary read. It
  would not get an unpinned `clock::current()`.
- The UI loop gains a second consumer thread, or work that runs outside `ui_loop` turns, such as a nested event loop
  for a modal. Each one must take a turn.

## 11. Prior art

- **rr and ReVirt** (`docs/m10/research-scroll.md:63-70`) log each nondeterministic input at its exact point in the
  consumer's execution, with the value the read returned. A clock read is such an input. Its point is the UI turn,
  not the producer's stamp.
- **Blinc** steps its replay clock to frame boundaries and selects the tree snapshot independently. Its time is
  configured playback time, not when work ran (`references/blinc/crates/blinc_recorder/src/replay/player.rs:283-305`,
  cited in `docs/research-2026-12-09-replay-docs.md`).
- **Rune** feeds the due script events at the start of a window turn (`references/rune/crates/rune/src/window/host/any_host.rs:64-77`):
  a turn boundary is the unit, as here.
