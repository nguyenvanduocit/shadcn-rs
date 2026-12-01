# MOTION-PURE round 1: brief (engine lane, cap 3)

- **Decision:** D150 (architect). Issue 229 is now owned by this task.
- **Claims:** `crates/gui/src/motion.rs`, `crates/gui/src/color.rs`.

## The bug

`motion::transition()` (`motion.rs:719-779`) gives a different answer when it runs a second time at the same `now`.

Example: a hover-in at clock T starts a run. At elapsed 0, `Color::mix_oklab(white, hover, 0.0)` returns 0.99999994 instead of white, because the OKLab round trip is not exact (`color.rs:112`).

A hover-out at the same T then reverses. That creates a run of duration 0 whose `end == now`, and the live frame samples it as 0.99999994.

The cold check (`check_frame`, `app.rs:1354-1448`) clones the motion state and calls `transition()` again at the same `now`. The test `now >= r.end()` (line 731) drops the zero-length run and returns exact white. So the button reports a repaint that no one can see.

This hits every overlay trigger in the docs shots: alert-dialog, dialog, drawer, dropdown-menu and sheet, under `GUI_COLD_CHECK=1`.

## Fix (D150)

- A transition is a pure function of (track, target, now). Running it twice at the same instant gives the same value and leaves the same state.
- A run whose end is at or before `now` when it is created or sampled is no run. Drop it and return the exact target.
- The ends of every mix are exact. `Run::value`, or a wrapper over `Mix`, returns `from` at output 0 and `to` at output 1, for every `Mix` type.
- Do not compare colours with a tolerance in the referee.

## Engine lane

1. **Research note.** Write `docs/research-2026-12-01-motion-pure.md`. Cover how two peers make a transition idempotent at the same timestamp: Chrome/Blink animations, plus one Rust peer in `references/`. Use `refx peers transition -a paint`, or the `refindex` MCP. Cite file:line.
2. **Red tests first.** Write each test below and show it fails before the fix.
   - Hover in, then out at the same clock, with `transition(ALL)` and a hover-bound background, under `play_motion` and `GUI_COLD_CHECK=1`. The architect's repro: a div with a hover background and `transition(ALL)`.
   - `transition()` called twice at the same `now` gives an equal value and an equal state.
   - The mix ends are exact.
   - Add a test for each failure class in `docs/failure-classes.md` that this touches.
3. **Generator.** Extend the motion seeded generator, or add one if there is none. Each step re-runs `transition()` at the same `now` and compares. Seed reversals at elapsed 0 and runs shortened to duration 0. Show that one broken variant fails it.
4. **After the fix, run plain and cold:**
   - the docs shots `target/debug/examples/docs --shots target/motion-pure/cold alert-dialog`, and dialog, drawer, dropdown-menu and sheet;
   - the motion lib tests;
   - `score.py --measure`.

Run gui clippy and rustfmt on your files. Write `docs/m10/motion-pure-r1-report.md`. Don't commit.

If you need another path, ask once and list every path you need. K8 runs in parallel and may want `motion.rs` later, for `motion::inert` and `leaving_copy`. Keep your change inside `transition` and `Run` and `Mix`.
