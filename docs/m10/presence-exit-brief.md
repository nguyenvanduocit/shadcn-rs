# PRESENCE-EXIT r1: build brief (orchestrator, 2026-11-30)

PRESENCE-EXIT is an engine-lane task under D131. Wave 4, critical, cap 3. It closes issue 160 and blocks three things:
- the presence block in PORT-base;
- the stage callbacks in PORT-overlay;
- the stage callbacks in PORT-menu.

## The gap

A run-once control node exits like this. `show`, `dynamic_view` or an `each` row closes. `Rows::start_exit` (`crates/gui/src/component/control.rs:553`, called at `:891`) freezes the leaving branch and keeps it, so it can paint its exit and be revived.

But only two places push `Stage::Exiting` and `Stage::Exited`: `Motion::left` (`crates/gui/src/motion.rs:1072-1087`) and the leaving pass (`:1360`, `:1380`). Both act only on nodes that left the layout. A retained leaving row never reaches either.

Failing scenario: `cargo test --locked -p primitives --test blocks presence_tells_its_four_stages_as_the_engine_reaches_them`. It expects `[Exiting]` and gets `[]`, with `play_motion` on and a 150 ms exit. Registering `on_stage` on the surviving parent gives the same result.

The legacy path (Open→Kept in `primitives/src/presence.rs:107`) does not apply to `show`.

## The contract (K4d plan row, `docs/plan-2026-11-21.md:835`; ADR-0025)

Every control-node exit reports its stages to the leaving branch's stage listeners, in order and exactly once:
- `Exiting` when the exit starts.
- `Exited` when it ends, or at once when nothing animates.
- Revival before the exit ends cancels the exit and reports re-entry (the stage the open path reports) on the same instance, with its state kept.
- An exit interrupted by disposal of the owner reports nothing further. Its queued stages are dropped (class 3).

There must be one mechanism that every control kind shares, the same one `Motion` uses. It must not be a per-kind patch.

## Engine-lane steps

1. **Research.** ADR-0025 and the K4d notes may already cover peers. If they have no peer section on exit-stage reporting, write a short `docs/research-2026-11-30-presence-exit.md` with file:line citations: Vue `Transition` hooks under `v-if`, Framer Motion `AnimatePresence` `onExitComplete`, Compose `AnimatedVisibility` `MutableTransitionState`. Use `refx` first.
2. **Failure-class tests, red before code.** Run each plain and with `GUI_COLD_CHECK=1`:
   - Class 7: exit under `show`, under `dynamic_view` (key change), and as an `each` row removal. Also a nested `show` inside a leaving `each` row.
   - Revival: reopen during the exit. Assert the same instance, the stage order, and no second `Exiting`.
   - Class 3: dispose the owner mid-exit. Assert no late `Exited` and no callback into the disposed scope.
   - Class 1: a stage callback panics. The exit still finishes, and the next frame is consistent.
   - Class 15: a frozen leaving branch's own user code stays stopped. Only the stage listener runs, through the one gate.
   - Class 13: N rows leaving at once costs work linear in N, with no per-frame growth.
3. **Generator.** Extend the structure or presence seeded generator so its random edits include close, reopen-mid-exit and dispose-mid-exit. Its referee checks the reported stage sequence against a model computed from the edit script, not from the live path (class 11). Show that a deliberately broken variant is caught.
4. Then the code.

## Claims and rules

- Claim (set by the orchestrator):
  - `crates/gui/src/component/control.rs`
  - `crates/gui/src/motion.rs`
  - `crates/gui/tests/presence_exit.rs` (new)
  - `docs/research-2026-11-30-presence-exit.md`
  - `docs/m10/presence-exit-r1-report.md`
- The generator file you need may be claimed by someone else:
  - `component/control/tests.rs` is claimed by POPFIX.
  - `layout/referee/tests.rs` is claimed by POPFIX.
  If so, put the generator in your new test file, or file a request with `guard.py issue`.
- Do not touch `primitives/tests/blocks.rs`. PORT-base owns it. Its scenario is your acceptance check: run it, and do not edit it.
- Other agents are active:
  - POPFIX (element.rs, layers.rs, layout/write.rs, access.rs);
  - LAY-OVERFLOW (layout/engine);
  - PORT-base and PORT-rest.
- Edit only with Edit/Write. Never use `/tmp`. Format only your own files. Run only the tests you touched, plain and cold. Then run `python3 tools/score.py`. Bindings, setups and unmounts must not rise.
- Do not commit. Write `docs/m10/presence-exit-r1-report.md`, then reply in a few lines.
