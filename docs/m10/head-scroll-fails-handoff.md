# Handoff: HEAD-SCROLL-FAILS (issues 960, 965)

Engine lane, r1. The 20 listed gui lib tests failed plain and cold on HEAD 3a476797
(`docs/m10/hsf/plain-red.log`, `cold-red.log`). No shared regression stops a scroll offset from reaching layout.
The failures have six causes. Five are accepted contract changes whose tests were never updated, because
only filtered runs happened after them (D238). One is a real determinism bug.

## Causes

| # | Cause (commit, decision) | Tests | Kind |
|---|---|---|---|
| 1 | SCROLL-SPACE 6c7ac438, ADR-0048, D272: boxes below a scroller stay in its content space. The offset lives on the scroller's `Scroll` and its content transform's `scroll`, which the compositor resolves on apply | layout ×4; interact `a_press_on_a_node_the_compositor_scrolled…`, `a_hit_among_twenty_thousand_rows…`, `a_wheel_handed_on_over_a_large_frame…`; windowed `list_anchor_*` ×3 | stale expectation and helpers |
| 2 | LIST-COORDS 7487dba7, D266, with ADR-0048 §2: rows sit at 1/64 px list-space y, and the drawn scroll is floored to a device pixel. A row asked for is exact in logical space and drawn up to 1 device px lower | virtual_list `a_row_asked_for_lands_exactly…`, `scroll_into_view…`, `the_readers_row_sorted…`, `what_a_fork_writes…` | stale expectation |
| 3 | FRAME-SLOT 18ec413a, ADR-0046: a frame entry keeps its slot while it is in the frame, so an insert before it no longer moves its index | interact `a_drag_follows_its_node…`, `a_drag_whose_node_goes…` (and `a_press_clicks_and_holds…`, which shares the helper and was red too) | stale premise |
| 4 | GUI-INPUT-EVENTS 10ac59a6: a wheel over a scroller goes to an ancestor's handler before default scroll (`ScrollNode::wheel_above`) | compositor `a_wheel_over_a_scroller_scaled_away…` | stale fixture |
| 5 | D170 de8e7d21: a colour's alpha is clamped to 0..=1 at every use | motion `same_clock_seeded_retargets…` (its oracle let an overshooting easing take alpha past 1) | stale oracle |
| 6 | REPLAY-TURN 1fafa6e1, ADR-0050, D289, D303. (a) Format-3 logs with observations are refused. (b) **Bug:** an idle turn pins `Instant::now()` (`window.rs` `UiHandler::idle`, `app.rs` `Pipeline::idle`), and `clock::Turn::at` let that real sample override a script. A Scenario that drives the live loop therefore read real uptime | (a) windowed `list_align_edge_overlay…`; (b) scroll `a_wheel_after_a_held_drag_move…` ("frame 3 at 30 ms after frame 2 at 903 ms") | (a) stale fixture; (b) engine fix |

Issue 965's reading, that "the properties carry content-transform offset (0,0), so the scroll never reached layout",
describes ADR-0048 working as designed. Since that change `offset` is in layout space and the scroll sits in
`TransformNode.scroll`. The test helper `showing` presented the raw paint properties and skipped the resolve
that the compositor runs on apply.

## Fix (engine)

`crates/gui/src/clock.rs` `Turn::at`: under a script the turn pins nothing, so reads go to the script, including
a move of it made inside the turn. Live (unscripted) turns are unchanged and still pin their instant (ADR-0050).
Regression tests: `clock::tests::a_turn_under_a_script_reads_the_script_not_the_instant_it_began_at` (red before:
it read 7 s instead of 10 ms) and `a_live_turn_reads_the_instant_it_began_at` (it guards the live rule). Failure
class 38 gained the scripted case.

## Tests updated (each cites the decision that changed the contract)

- `layout/tests.rs`: the box stays at 0 in layout space, and the window position goes through
  `testing::window_bounds` (D272). The first test also asserts that no scrollport clip is set on the box, and
  `Frame::window_clip` equals the list. The hidden-scroller tests assert that the replacement has offset 0.
- `interact.rs`: `showing` resolves through `compositor::resolve_layout_scene`, as the compositor does on apply
  (D272). `shifted` hides the target so that its slot frees, a sibling takes that slot, and the target is shown
  again in another slot, all unseen by input (ADR-0046). The wheel-handed-on test asserts that the first event
  also reads at most 2 nodes, which tightens the old expectation of more than 20,000 (ADR-0046 id index, ADR-0048
  and D273 scroller projection).
- `compositor/tests.rs`: the wheel handler is a sibling painted under the scroller, not its ancestor
  (GUI-INPUT-EVENTS).
- `motion.rs`: the oracle clamps alpha to 0..=1 (D170).
- `list/virtual_list.rs`: `rows()` is in the viewport's logical space, with the device-floor share of each
  scroller in its chain taken off. This is the rule the list generator uses since LIST-COORDS and SCROLL-SPACE
  (D266, D272).
- `list/virtual_list/windowed/tests.rs`: `shown_rows` is in window space (D272). The overlay log is format 4
  with a setup turn (D289, D303).

## Proof

- Red: `docs/m10/hsf/plain-red.log` and `cold-red.log` (20 of 20 FAILED).
- Green: `docs/m10/hsf/plain-green.log` and `cold-green.log`: 22 of 22 (the 20 and the 2 clock tests), plain
  and `GUI_COLD_CHECK=1`.
- Neighbours, plain and cold: `list::virtual_list::tests::` and `list::virtual_list::windowed::tests::`
  (138 of 138), and the four other interact tests that use the changed helpers.
- Clock neighbours (`clock::`, `field::`, `window::`, `compositor_state::input_log|replay`): 107 ok.
  `the_synthesized_logs_are_as_generated` fails before this change too (v2 fixtures against the v3 writer since
  10ac59a6), and is filed. The GPU fault suite `a_fault_before_any_input…` (offscreen, real clock, not scripted)
  was stopped after 12 CPU-minutes without a result.

- After the formatting edits, the run was repeated: 23 of 23 plain and cold (the 20, the 2 clock tests and
  `a_press_clicks_and_holds…`).
- `score.py --measure` (`docs/m10/hsf/score-measure.log`): the only REGRESS lines are issue 828's two known
  slice/command lines. The WARN lines are the same as in `hit-table-incremental-r2-score.log`.
- `tools/check.sh <claimed paths>` (`docs/m10/hsf/check.log`): PASS.

## r2 (review r1: Codex FAIL, Claude PASS)

- **E1.** The r1 fix chose the clock from the thread's script cursor. A Scenario dropped during a live
  window's setup therefore left a script behind, and the live frame read 0 ns. Now:
  - `Turn::at` always pins.
  - The caller chooses `clock::TurnClock::{Live, Script}`, through `run_turns`, `start_ui_turn`,
    `held_work_turn`, `quit_turn` and `UiHandler::idle`. The live window, `ui_loop` and the field probe pass
    `Live`; only the Scenario-driven `run_ui_loop` passes `Script`. `Live::idle` (app.rs) pins `Live`.
  - `clock::ScriptHold` (`script_held`) is held by `Scenario::create`, `Scheduler` and `snapshot`. The holds
    count, so two Scenarios share one script. When the last hold goes, a thread that ran live before runs live
    again: the wall epoch and frame time are restored and timers keep their remaining delay. A thread that
    was already scripted keeps its script.
  - Red before the fix: `tests/turn_clock.rs` `live_frame_reads_its_turn_sample_after_setup_used_a_script`
    (frame read 0 ns, setup finished at 421 ms) and `a_dropped_scenario_leaves_no_script_behind`. Both are
    green after it. New unit test: `clock::tests::the_last_script_hold_to_go_returns_a_live_thread_to_live`.
    `a_live_turn_reads_the_instant_it_began_at` now also runs with a script left on the thread.
- **E2.** `rows()` returns logical positions. For each row it also asserts:
  - the drawn top equals the layout box minus the offsets it floors independently;
  - `0 <= drawn - logical < 1 device px` per scroller (D257).
- **E3.** `Turn` no longer consults any predicate. `ScriptHold` uses the public `scripted()`, which counts a
  replay too, so it is one rule.
- **E4.** Class 38 now covers the caller's choice, the instant `field::turn` records under a script (the one
  the turn read: `TurnClock::begin` returns it), and the Scenario drop.
- Filed: a field replay's process-global clock (`REPLAYING`/`ORIGINS`) leaks into concurrent tests.
  `clock::tests::the_wall_time_is_one_sample_per_frame_shared_by_the_cold_build` fails whenever any
  `field::replay::tests` test runs beside it. Probe: on the wall test's thread, `scripted()` is true, the clock
  reads 0 ns and the date is the replay's fixed day. The wall test's thread is untouched by r2.

## Machine check for the class

- The escaped engine class is real time leaking into a scripted clock. The clock unit test pins it, and failure
  class 38 now asks the question.
- The layout and list generators could not have caught causes 1 to 5, because those were expectations. Both
  generators already judge window positions against an independent parent chain (SCROLL-SPACE).
- The gap that actually let 22 reds stand is process: nothing runs the tests a contract change leaves stale.
  It is filed for the engineering-manager.

## Issues filed

- The synthesized input-log fixtures are stale (engineering-manager).
- The `ListState::scroll_to` doc says "exactly", but the as-built placement is exact in logical space only
  (architect).
- The process gap above (engineering-manager, systemic).
