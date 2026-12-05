# Research: ENGINE-FAULT, the fault and recovery tail (2026-12-05)

Task ENGINE-FAULT (D219, engine lane, cap 3). Issues 20, 27, 15, 19, 21, 138, 176, 61. refx was down; peers read
with grep.

## Triage

| Issue | At HEAD | Outcome |
|---|---|---|
| 20, 19 | Reproduced: past `FromRender::Failed` the own frame waits until the channel is empty (`window.rs` ui_loop, the `try_recv` drain), so a flood holds it back with no bound | fixed here |
| 15 | Reproduced: past `Failed` each own frame's commit goes into a channel nobody reads, no spare comes back, and `feedback` stays at the last drawn frame | fixed here |
| 27 | Not reproducible: `Tracked` keeps `ran` (the closure and input of the last run, which gave or panicked) apart from `value` (`layout/binding.rs` `Tracked::update_over`), and `PhaseBinding::evaluate` short-cuts on `failed`. The repro is kept as a regression test over text, style and attribute bindings | closed: regression test |
| 21 | Done before: the fault text says a runaway sets aside a live value that never ends (`engine/frame.rs` `impl Display for Fault`). ADR-0035 records T1's carve-out ("T1's carve-out, a runaway"). Ending such values live would mean running a destructor that reschedules itself without end. The threat model puts that out of scope (AGAINST: a fault that names it, no more). | closed: regression test on the fault text |
| 138 | A determinism ownership contract for generic keys without `Ord`. Not fault/recovery. | re-homed to architect |
| 176 | Class 13 cost; the fix changes the frame contract (entries addressed by stable slot) | re-homed to architect |
| 61 | Needs a reactive-core attribution rule (ADR-0034/0036) | stays with RTRACE |

## Peers: where a frame goes among queued input (issues 19, 20)

- **Android.** `Choreographer.FrameDisplayEventReceiver.onVsync`
  (`references/android-frameworks-base/core/java/android/view/Choreographer.java:1507`, `:1538-1540`) posts the
  frame as a message stamped with the vsync time (`sendMessageAtTime(msg, timestampNanos / NANOS_PER_MS)`). The
  looper's queue is ordered by that stamp. Messages queued before the frame fell due run first, and the ones
  that come later run after it. `ViewRootImpl.scheduleTraversals`
  (`references/android-frameworks-base/core/java/android/view/ViewRootImpl.java:2983`) also posts a sync barrier,
  so ordinary messages wait behind the traversal. No input rate can hold the frame back without a bound.
- **Our granted path (ADR-0033).** A grant is a message on the same channel, so it already takes its FIFO place.
  Issue 19's note says the same: "a grant's FIFO position bounded that wait".
- **Failure the peers avoid.** "Drain until empty" (our loop past `Failed`) starves the frame for as long as the
  producer keeps up with the consumer. The input flood in `past_the_render_threads_end_an_input_flood_...` shows
  it: no frame ran before the 1000th input.

**Rule adopted: Android's stamp order, applied with no stamp.** When the own frame first falls due, the UI moves
everything queued at that moment out of the channel into `ahead`. It handles those messages, then runs the frame.
Anything that arrives in the meantime waits behind the frame, as if the frame had been posted at its due time. The
wait is bounded by the queue length when the frame fell due. The earlier r16 rule still holds: a frame longer than
an interval does not make queued input wait, because input queued before the frame goes first. Messages need no
stamp, because the channel's order is already arrival order.

## Peers: a commit past the consumer's end (issue 15)

- Rust's `std::sync::mpsc::Sender::send` returns `Err(SendError(t))` and hands the unsent value back once the
  receiver is gone (std docs). Alacritty wraps the same error (`references/alacritty/alacritty_terminal/src/event_loop.rs:357-362`).
- **Rule adopted:** a commit that cannot be sent becomes the next spare. `Painter::record` clears a spare before
  filling it (`paint.rs`, `commit.clear()`), so a commit that was never applied can be reused safely. At `Failed`
  the link's sender is swapped for one whose receiver is already dropped. From then on every send fails
  deterministically, even while the render thread is still unwinding and holds its receiver. The feedback is reset,
  because nothing is drawn or held any more.

## Gap

No peer runs a UI-owned frame clock after its compositor thread has died. Android's fallback is an ANR or a
restart. This project keeps the window live (ADR-0033), so the ordering rule above is applied to a clock the UI
owns.
