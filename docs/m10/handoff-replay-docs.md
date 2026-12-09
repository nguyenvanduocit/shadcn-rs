# REPLAY-DOCS round 1

Issue 292 starts in the timed replay event arm. It advances the virtual elapsed clock before dispatch. The old clock path also replaced `FRAME_TIME` with the event timestamp. A focus input can start a colour transition in the layout refresh before the next main frame, where motion samples `clock::frame_nanos()`. Live uses the last grant's presentation time there. Replay started the transition later and repainted the still-empty name field after live had stopped repainting it. In the archived log order, the frame 5 digest precedes both the draw observation that shows focus and the IME commit of `Ada`.

The event advance is in `crates/gui/src/compositor/replay.rs:1474`. The old clock write is still the scripted path in `crates/gui/src/clock.rs:529`. The input refresh lays out in `crates/gui/src/app.rs:1003` and motion reads the frame time in `crates/gui/src/motion.rs:1298`. Grants supply the frame sample in `crates/gui/src/app.rs:1260`.

Recorded playback advances elapsed time for inputs, mail, timers and grants. Main frames sample their grant's presentation time, and work between frames keeps that last sample. The compositor draws at its recorded display time. Synthetic schedules use one scripted time for both clocks.

`form_replay_waits_for_presented_focus_and_text` in `crates/gui/tests/field_replay.rs` records an offscreen session and waits for presented focus and presented `Ada` before submitting. Its seeded intervals exercise the focus colour transition across different grants. `generated_recorded_turns_keep_the_last_granted_frame_time` in `crates/gui/src/field/replay.rs` adds an independent check of the elapsed and frame timestamps seen by an input handler and by the timer it arms between two grants.

The existing docs driver has a separate content-space coordinate bug following SCROLL-SPACE, filed as APP-DOCS issue 772. The docs verification probe temporarily mapped those two clicks into the viewport and added the presentation waits through the GUI test build. The probe was removed from the source.

| Verification | Plain | `GUI_COLD_CHECK=1` |
| --- | --- | --- |
| Docs probe before the fix | 0/12 divergences | 12/12 divergences, 3 at frame 5 and 9 at frame 6 |
| Docs probe with the fix | 0/12 divergences | 0/12 divergences |
| GUI form test with the old clock write restored | 12/12 digest divergences | 12/12 digest divergences |
| GUI form test with the fix | 0/12 divergences | 0/12 divergences |
| Recorded-turn generator with the fix | 8/8 seeds passed | 8/8 seeds passed |

The GUI form repetitions ran one isolated capture per seed with `ITERATIONS=1` and `SEED=0..11`. Each accepted capture reproduced the submit panic after the app read `Ada`. In the broken variant, only the setter used by `advance_recorded` was changed back. The final source also passed the default four-seed GUI form test once in each mode.

The first scoped `tools/check.sh` exited 1. The component lint tests, eight motion checks, primitives doctests, formatting and the generic-edge scan passed. The public API snapshots, shadcn rustdoc and doctests, and workspace compile hit concurrent CMD-KEY changes (issues 775–777). The scoped Clippy step found fixture lint errors, which were corrected in the test. Both `cargo check -q -p gui --locked` and `cargo clippy -q -p gui --all-targets --locked -- -D warnings` passed independently.

The second scoped run exited 1 after passing the workspace compile, API snapshots, doctests, motion checks, formatting and generic-edge scan. Its GUI all-targets Clippy step stopped in the concurrent `crates/gui/tests/backdrop_review_repro.rs` fixture with errors E0639 and E0433, filed as BACKDROP-ISO issue 779. A final `cargo clippy -q -p gui --test field_replay --locked -- -D warnings` passed.

### Follow-up issues 778 and 772

- **778** The replay fixture copies the `TextField` handle and uses reasoned `#[expect]` attributes for the intentional submit panic and the recorder setup and output checks. The requested GUI all-targets Clippy run reported diagnostics only in the temporary `backdrop_review_repro.rs`. Strict Clippy passed for the GUI library and `field_replay` test together.
- **772** The checked-in docs driver uses `gui::testing::window_bounds(frame, node)` to locate the name and submit controls under the scroller. The exact `field_submission::field_replays_a_form_submission` test passed once plain and once with `GUI_COLD_CHECK=1`. The temporary probe is absent from the source.

## Round 2

- **Setup timers.** The previous replay initialized elapsed time to zero before calling app setup. A late live window armed its timer on the process clock, so replay drained a 700 ms timer before the first frame. Live setup now takes one elapsed sample at the callback boundary and records it as `setup-ns`. Replay initializes its elapsed origin from that integer before setup. Older captures without the metadata use zero, and schedule minimization keeps the metadata.
- **Presentation hover.** The old Drawn arm converged hover with the elapsed time of the last UI action. A stationary pointer over a compositor-scrolled target armed a 30 ms timer at 30 ms even though the target's frame presented at 1,000 ms. New captures log `obs hover` from UI idle after the draw for the named presentation has entered the log. The callback and the recorder share the idle turn's elapsed sample. Recorded main frames leave that convergence to idle, and replay consumes the hover observation at the recorded UI time. Older captures use their implicit draw-driven hover schedule.
- **Regression coverage.** Before the changes, both exact tests failed plain and cold. The late setup test diverged at the first digest, and the hover timer fired at 60 ms. The permanent hover test names the UI turn at 1,004 ms and expects the timer at 1,034 ms, with a grant between drawing and showing the target. The temporary review repro file was already absent at the start of the round. The existing seeded replay generator now varies the late start and checks a setup timer, a click and a timer armed by that click against their expected elapsed and frame times.

The setup sample is in `crates/gui/src/app.rs:2464`, the replay origin is in `crates/gui/src/field/replay.rs:717`, and the recorded-draw watermark is in `crates/gui/src/field.rs:1125`. `crates/gui/src/compositor/replay.rs:1706` delivers the hover observation as a UI turn.

Both regressions and the presentation-wait form fixture passed twice plain and twice with `GUI_COLD_CHECK=1`, including a paired rerun after extending the elapsed sample to the full UI turn. Each form fixture run used four seeds and checked that the live capture contained a hover observation. The exact docs form submission passed once in each mode. The recorded-turn generator passed all eight seeds in each mode, and the input log round-trip passed once in each mode.

Scoped `tools/check.sh` exited 1. Component lint tests, eight motion cases, public API snapshots, formatting and the generic-edge scan passed. The remaining steps and a focused Clippy retry stopped because Cargo required a lockfile update for concurrent RESIZE-SYNC manifest changes (issue 789). An earlier shared MSG-SCROLL compile blocker (issue 786) cleared before the passing replay tests.

## Design step (architect)

Decision **D289** (architecture). The contract is in [ADR-0050](../adr/0050-a-ui-turn-reads-one-logged-time.md),
which is proposed and amends ADR-0040 and ADR-0015. ADR-0050 is canonical. This section holds the answers to the
five questions and the scope of round 3.

### The rule

**Every UI turn reads one elapsed time: the sample taken when the turn starts. The log records that sample before
anything the turn does. Replay moves the UI's elapsed clock only to logged turn samples.**

- **Turn.** A turn is app setup, one handled message, or an idle step that runs a timer or converges hover.
- **Live.** `clock::current()` returns the turn's sample for the whole turn, telemetry on or off. Due timers drain
  first, at that sample.
- **Line placement.** A line whose work the UI does rides inside the message that does it, so the UI writes it in
  the turn that handles it. That covers routed events with their `seen`, wheels the compositor hands on, mail, told
  events and grants.
- **Log.** Format 4 writes `<T> obs turn` before a turn's first line and before its first app work.
- **Replay.** At `obs turn T`, replay sets the elapsed clock to T and drains timers due by T. No other line moves
  the elapsed clock. A grant still sets the frame clock.

Why the line must ride with its message: the record and the work are two queue messages today, and an idle turn
can run between them. Several producers also share the queue: the render thread, the platform thread on the
straight path, and the UI's own frames. A UI-side sample written on the `Record` line, or pairing records with
messages by count, gives the wrong time again. Our scroll replay already failed by pairing by count
(`docs/m10/research-scroll.md:63-70`).

### 1. Does it remove the per-case `setup-ns` and hover special cases?

It subsumes both, and then deletes the special code:

- **Setup.** Setup is turn 0, and its `obs turn` is the first body line. Replay reads it as its origin before setup
  runs. This deletes `setup-ns`, `Line::Setup` and `FieldFacts::setup_stamp`.
- **Samples.** `field::sample` and `clock::ElapsedSample` become one `clock::Turn` guard, used by every turn.
- **Hover.** `obs hover <n>` stays, but only as the logged *decision*: which presentation idle hover converged on,
  which is a read of the render thread's timeline. Its time is its turn's line. This deletes `hover_inline`,
  `hover_as_logged` (NIT 1 goes with it) and `advance_recorded`, plus the `advance` calls in the Event, Mail, Grant
  and Hover arms.

### 2. Observer effect

The rule (ADR-0050 §3.5) is that telemetry may delay *when* the UI sees something, by a delay live could already
have. It may never change *what* a turn computes from what it sees. Apply it to the round-2 code:

- **Rule changes, which must become unconditional:**
  - setup pinned only with a field sender (`app.rs:2464`);
  - hover converged inline at frame end only without telemetry (`app.rs:2182`, `hover_inline = !field::enabled()`).
- **Schedule delay, which is allowed:** `field::hover_ready`. It postpones the idle turn's look at the timeline
  until the draw record has crossed the queue. That is one hop, and a schedule live can take with telemetry off.

PLAUSIBLE 2 is therefore real for the first two. They are fixed in round 3 below.

### 3. Old logs without the field

- A recorded field log of format 3 (it has `obs` lines) is refused with a named reason: "log format 3 predates UI
  turn samples; record it again". Nothing has shipped, and we do not keep backward compatibility.
- Synthetic logs (no `obs` lines) and non-field compositor logs keep `advance_to`. Their stamp is the handling time
  by construction. That is the valid live schedule in which every turn happens at its stamp.
- The round-2 `setup-ns` logs were never committed or released, so nothing needs them.

### 4. The referee

These are all in ADR-0050 §8. Each has a broken variant shown to fail.

- **Live recorded referee.** It records an offscreen session:
  - click 1 blocks 40 ms;
  - click 2, sent right behind it, arms `clock::after(40 ms)` while a transition keeps frames coming;
  - every app callback appends `(name, clock::current_nanos())` to a trace.

  Replay must be `Clean`, *and* its trace must equal the live trace. The live trace is what live code read, so it is
  independent of replay's clock path. The slow handler makes the lag certain, so the broken variant (advance at
  stamps, or ignore `obs turn`) fails every run, not 2 in 4.
- **Pin referee, telemetry off.** Two reads of `current_nanos()` 5 ms apart, in one handler and in setup, must be
  equal. Broken variant: pin only when `field::enabled()`.
- **Generator.** Extend `generated_recorded_turns_keep_the_last_granted_frame_time` to format 4:
  - turn samples lag their stamps by a seeded, nondecreasing amount;
  - tick turns are interleaved;
  - one timer falls due between an event's stamp and its turn, and one between a grant's stamp and its frame turn
    (PLAUSIBLE 1).

  The expected samples come from the generated numbers.
- **New failure class 38**, "A recorded time that is not the time the recorded work read". The question it asks: for
  each logged turn, does replay install the time the live consumer read when it ran the work, or a producer's
  stamp or a neighbouring line's time? `docs/failure-classes.md` is claimed by RESIZE-SYNC, so the class is added by
  the follow-up task.

### 5. Files, and whether window.rs can wait

The full rule touches these files:

| File | Change |
| --- | --- |
| `clock.rs` | `Turn`, `advance_turn` |
| `window.rs` | `ui_loop` takes a turn per step and writes the line batches; the `returning` match on `Record` shrinks |
| `compositor/mod.rs`, `compositor/thread.rs` | `FromRender` carries the batch, at about 8 producer sites |
| `compositor/input_log.rs` | `Observation::Turn`, version 4; `Forwarding` fills a batch |
| `field.rs` | the turn line |
| `app.rs` | setup and idle under `Turn`; no `hover_inline` |
| `field/replay.rs` | origin from turn 0, v3 refusal, generator |
| `compositor/replay.rs` | version-4 arms |

Tests: `tests/field_replay.rs` and `docs/failure-classes.md`.

RESIZE-SYNC (r1/3) claims `window.rs`, `compositor/mod.rs`, `compositor/thread.rs` and `failure-classes.md`, and it
is changing `FromRender::Told` itself. No minimal hunk exists: the rule needs the message protocol, not one line in
`ui_loop`. A UI-side sample written on the `Record` line only moves the bug, for the reason given under "The rule".
So the full rule must wait for RESIZE-SYNC to release those files.

### Round 3 scope (the last round), then commit

Round 3 does only the observer-effect fix, so that the commit adds no telemetry-dependent rule. It touches
`app.rs`, `field.rs`, `clock.rs` and `tests/field_replay.rs`, and nothing claimed by others.

1. **Setup pin.** Pin setup to one sample whether or not a field sender exists. Write the `setup-ns` line only when
   one does.
2. **Hover.** Converge hover in the idle turn whether or not telemetry is on: `hover_inline` is `false` on the live
   path. Pin the idle hover turn unconditionally. `Scenario::draw_with` keeps its inline schedule; it is not live.
3. **Tests**, each failing without its change:
   - with no field config, setup reads `current_nanos()` twice around a 5 ms sleep and the reads are equal;
   - with no field config, the frame turn leaves hover unchanged and the next idle turn converges it (assert on the
     frame report or the hover key at frame end).

Round 3 leaves IMPORTANT 1 (input, mail and told at producer stamps) and PLAUSIBLE 1 (grant consumed late) open. Both
are filed for **REPLAY-TURN**, a new engine-lane task (to be created by the EM) that builds ADR-0050 once RESIZE-SYNC
releases its files. It needs a perf-DX consult first, on one `Instant::now` per turn and the `obs turn` line volume
(ADR-0050 §7). It also needs a short peer note: rr's consumer-point logging is the prior art, and Blinc and Rune are
the producer-time and turn-boundary contrasts.
