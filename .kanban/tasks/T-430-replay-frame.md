# T-430: REPLAY-FRAME
> Replay and frame timing match the live run in the cases left.

- **priority**: low
- **effort**: M

## Criteria
- [ ] Replay and frame timing match the live run in the cases left.

```gherkin
Scenario: Issue #1206
  Given a view that shows how many displays gui::window::displays() lists
  When a display is added
  Then the view shows the new count, and a replay of the session shows it too
```

```gherkin
Scenario: Issue #1253
  Given a field report of an app that registered a font of its own
  When it is replayed by a build that registers another font, or none
  Then the replay says that the fonts differ
```

## Notes

- lane: normal
- status: parked
- round: 0

### Open issues

- #1253 (open, minor) · 2026-12-28 · agent · from D560 · owner REPLAY-FRAME: the font fingerprint of a field report leaves out the fonts an app registers. `environment()` (crates/gui/src/field.rs:197) hashes the fonts of a parley FontContext of its own, which holds the machine's fonts only, not those of `gui::text::register_font`. The report of an app with its own font therefore names a font set without it, and a replay by a build with another font, or none, can lay text out differently without saying why. Read in the code, not reproduced.
- #1206 (open, systemic) · 2026-12-26 · agent · from cove T-133 · owner REPLAY-FRAME: gui::window::displays() (crates/gui/src/window.rs:2359) reads a process-wide static the platform loop writes. It is no signal and no log records it: a view that reads it is not told of a change, and a replay can see another value. Read in the code at fcebc16f, not reproduced.
- #147 (open, minor) · 2026-11-30 · orchestrator · from FIELD-REPLAY · owner REPLAY-FRAME: Non-field input-log replay waits a fixed 5 s wall-clock for job mail (crates/gui/src/compositor/replay.rs:1636-1643, non-field branch). This is the same class 25 shape the field path drops in ADR-0040 'Replay watchdog' rule 4: under load a slow but correct job reads as missing mail. It has no watchdog to hand the wait to. Fix it when that path gets one, or use the same cancellable sliced wait. | 2026-11-30 orchestrator: re-homed FIELD-REPLAY->F3: non-field replay 5 s mail wait; outside FIELD-REPLAY's field path (D123 covers the field path) | 2026-12-07 orchestrator: re-homed F3->POST-RELEASE: user-approved triage 2026-12-07: owner milestone has no ledger task (old M-plan, BACKLOG, F3/F4, text/a11y); field data ranks it after release | 2026-12-26 triage: re-homed POST-RELEASE->REPLAY-FRAME; read in the code at a96aefa3, still there
- #858 (open, minor) · 2026-12-09 · orchestrator · from REPLAY-TURN · owner REPLAY-FRAME: Pre-existing (REPLAY-TURN r1 Claude review): field replay flushes held drag moves at every 'obs diverted' line (compositor/replay.rs:1601-1604 flush(s,&mut held)), but live flushes them only when the render thread sends FromRender::Diverted, which it does only if pulled, gesture or returning is set (compositor/thread.rs:925-931); with a plain pointer drag none is, so live keeps the moves held and resamples them at the next frame turn (window.rs:893) while replay runs the drag handler earlier with the last raw move. Repro: render panic mid-drag (Offscreen::panic_render at move 60 of 240, 0.7 ms apart, on_drag recording clock::current_nanos): Replayed::Clean but the drag callback trace differs in 8/8 rounds (e.g. live drag at 346.372584 ms in the frame turn, replay at 338.639834 ms at the diverted line). Fix direction: log whether the divert handed the UI anything (or carry the line in the Diverted message) and flush in replay only then. | 2026-12-26 triage: re-homed POST-RELEASE->REPLAY-FRAME; kept open, needs a run or a closer read to confirm
- #859 (open, minor) · 2026-12-10 · orchestrator · from REPLAY-TURN · owner REPLAY-FRAME: Live::idle can execute a devtools request (Attached::run -> Showing::send) without a field boundary record. Its turn is pinned, but replay cannot reproduce the command or its position until devtools actions are represented as input. Codex and Claude REPLAY-TURN r1. Codex offscreen reproduction hits the existing attach mailbox scope assertion first. | 2026-12-26 triage: re-homed POST-RELEASE->REPLAY-FRAME; kept open, needs a run or a closer read to confirm
- #860 (open, minor) · 2026-12-10 · orchestrator · from REPLAY-TURN · owner REPLAY-FRAME: The public low-level WindowHandler idle hook can call arbitrary user code and has no field replay protocol. REPLAY-TURN r2 pins its clock, but only the standard app pipeline can say whether idle ran user code and replay its recorded work. See Codex REPLAY-TURN r1. | 2026-12-10 engineering-manager: re-homed POST-RELEASE->REPLAY-TURN: crates/gui/src/mailbox.rs is in REPLAY-TURN's active claim (r2) and its uncommitted thread_local ORDERED_ENDS at mailbox.rs:119 is that task's mid-edit; FIELD-WIRE committed mailbox.rs at ef64df68 without it; checkable: git diff crates/gui/src/mailbox.rs and the ledger claim | 2026-12-10 engineering-manager: re-homed REPLAY-TURN->POST-RELEASE: undo: the previous re-home of this row to REPLAY-TURN was an off-by-one by the orchestrator (meant issue 861); this WindowHandler idle-hook finding returns to its filed owner POST-RELEASE unchanged | 2026-12-26 triage: re-homed POST-RELEASE->REPLAY-FRAME; kept open, needs a run or a closer read to confirm
- #907 (open, minor) · 2026-12-10 · orchestrator · from REPLAY-TIMELINE · owner REPLAY-FRAME: class 43: after a remode (Timing::reset clears reserved) one frame can be drawn for the SAME vblank V as the last presented frame N (aim floors at the timeline's last present_at, equality allowed). The display shows N at V and N+1 one vblank later, but seen_at(t) (compositor/mod.rs:1305) returns N+1 for [V, V+1), so input in that one vblank routes through N+1's hit tables. Possible fix: when the floor binds and reserved is None after a reset, aim at vsync.next_after(floor) if the last frame actually presented. Not reproduced natively. | 2026-12-26 triage: re-homed POST-RELEASE->REPLAY-FRAME; kept open, needs a run or a closer read to confirm
- #908 (open, minor) · 2026-12-10 · orchestrator · from REPLAY-TIMELINE · owner REPLAY-FRAME: class 43, out of scope, no repro: after a non-exact blank frame (resize fallback, not composed so not in the timeline) a granted or resize-turn frame can tick scroll physics (scrolls.tick) a few ns before that blank frame's time; check that scroll tick tolerates a time slightly before the last tick. | 2026-12-26 triage: re-homed POST-RELEASE->REPLAY-FRAME; kept open, needs a run or a closer read to confirm
- #952 (open, minor) · 2026-12-11 · orchestrator · from TIMER-SPAN-REDRAW · owner REPLAY-FRAME: Class 13 (steady-frame redraw), found reviewing TIMER-SPAN-REDRAW r1 (Claude): Pipeline::drain_timers answers a frame due when any timer ran, whether or not it wrote anything (app.rs:1982 'timers || changed', fed to window.rs:494 wants and Pipeline::idle app.rs:1997), and Pipeline::mail does the same for any delivered value (app.rs:1944 'got.got() || changed'). A polling timer or mail that changes nothing draws a full steady frame each time. The profile (D1) treats the same turn as no frame due, so engine and profile disagree about what is due (related: issue 930, cause bits on such steady frames). Verify the intent, then answer only what changed (take_due, dirty, animating). | 2026-12-26 triage: re-homed ORCH->REPLAY-FRAME; read in the code at a96aefa3, still there
