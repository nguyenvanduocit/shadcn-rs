# ON-LAYOUT-REMOVE brief (port lane, cap 2)

Canonical: ADR-0054 §7 item 4 (`docs/adr/0054-a-list-publishes-what-it-laid-out-and-calls-no-owner.md`), D410 (scope),
D411/D412 (tracked outputs + `Stick`), D427 (`ListView::end_space`). Failure classes 57 and 59 (`docs/failure-classes.md`).

## Goal
Delete `ListState::on_layout` (`crates/gui/src/list/virtual_list.rs:2461`) and `ScrollHandle::on_layout`
(`crates/gui/src/scroll.rs:1005`) and the two gate sites that call them. No shim, no cfg gate. Every caller reads the
tracked outputs instead (`ListState::view()/rows()/stick()/wheels()/focused_row()/end_space()`, the scroll handle's
published outputs) and steers with `set_stick` / `ScrollHandle::follow_end`.

## Callers to move (2026-12-12 grep)
- chatcn (D410: caller updates only, no new elements, unwired B34-B52 sources untouched):
  agents/reasoning.rs, chat_layouts/tree_chat.rs, collaboration/follow_mode.rs, computer_use/action_filmstrip.rs,
  content/ansi_output.rs, evals/model_compare.rs, marketing/hero_terminal_agent.rs, marketing/sticky_device_story.rs,
  playground/response_compare.rs, research/research_progress.rs, runs/agent_lanes.rs, workspace/artifact_panel.rs,
  writing/deck_generator.rs, tests/it/workspace.rs.
- gui-pbt/tests/virtual_list.rs; gui/tests/{dispatch_kinds, fork_r17, k4d_gate, k4d_r2}.rs.
- Inside gui (also claimed): engine.rs (:4513 test), engine/turn.rs, layout/place.rs, list/mod.rs, lib.rs re-exports,
  compositor/tests.rs, list/virtual_list/windowed/tests.rs, tests/process_state.rs; chatcn tests/it/writing/compose.rs,
  gallery/writing/deck_generator.rs; primitives scroll_area.rs and tests/structure.rs if they still name the payload
  types; docs/api/gui.txt snapshot. `ScrollLayout` / `ListLayout` stay only if a published output still uses them.
- NOT in scope: `Splitter::on_layout` / `Resizable::on_layout` (primitives/splitter.rs, shadcn/resizable.rs,
  chatcn/workspace/resizable.rs, primitives/tests/structure.rs:3191). That is a different API (pane sizes).

## Rules
- A caller that returned `true` from `on_layout` to ask for another pass now writes a signal from an effect or derives
  with a Computed; reading a published snapshot right after writing a request is class 59 — prefer the request you made.
- A test that probed the engine through `on_layout` asserts on the published outputs or the presented frame instead,
  never on the model input (class 35).
- Workspace check at done: `grep -rn "on_layout(" crates` shows only the splitter/resizable API.
- Tests: only the touched tests, plain and with `GUI_COLD_CHECK=1`; `score.py --measure` no regress. No full suites (D238).
- Engine contract change needed → stop and `guard.py issue`, do not patch gui beyond deleting the two hooks.
