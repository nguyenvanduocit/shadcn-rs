# Wave C/D clip-fix: round 15 report

Brief: `/tmp/m10/wavec-d-fix-r15.md`. Review it answers: `/tmp/m10/wavec-d-opus-r15.md`.
Goal: make opting out impossible. No commits; no git-state changes; edits by Edit/Write only.
The rules are written into ADR-0015, the turn rule, rules 1-7
(`docs/adr/0015-gui-runs-on-three-threads-timed-by-presentation.md`, lines 577-647).

"Fails without" below means: the fix was reverted in my own lines, the test was run and failed, and
then the fix was restored. All reverts are restored.

## Decision 1: one `engine::turn` owns every entry from outside

**Change**
- New module `crates/gui/src/engine/turn.rs`.
- `turn(window, work) -> Option<R>` is the only function that enters a window (through the guard)
  and opens the dispatch. `dispatch` is private.
- A turn inside another shares the outer dispatch. It returns `None` when a panic ended it.
- `Pipeline::turn` (in `app.rs`) wraps every pipeline entry:
  - It takes in what the compositor scrolled that was handed on with the input or frame first
    (`take_in_pulls`), so the pull and the work it came with are one turn.
  - `take_pulled` now only queues.
  - The old internal enters in `route`, `rehover_shown`, `lay_out` and `draw_frame` are removed.

**Entries into a turn** (the complete list; ADR-0015 rule 1)
- Input: `Pipeline::input_shown` and `input_on` (from the platform, a Scenario, or the devtools).
- A frame: `draw_with`. `draw_frame` takes the pulled scroll, then `take_in_pulls`, then
  `pulls_moved`.
- Hover converging: `converge`.
- Mail:
  - `mail_waiting`, for the platform and for a replay;
  - the frame's delivery in `Scenario::render_for`, as `pipeline.turn(|_| mailbox::deliver())`.
- Timers:
  - `idle`;
  - `Scenario::at`, `finish_raster` and `compositor_wheel`, which advance the clock through
    `pipeline.turn`.
- A caller's act: `act`.
- Window activation: `set_window_active`.
- What the platform told: `Scenario::told`, through `engine::turn` with `take_told`.
- Accessibility: `access_update` (through `access_update_in`), `access_tree` and `access_probe`.
- The IME's target: `ime_target`.
- A devtools command: `devtools::execute`, which goes through `engine::turn(&window, ..)`. A turn
  that ends in a panic answers `Err("the command panicked")`.
- Making a window (`FocusRoot::new`) makes nothing current.
- `Scenario::take_pull` is `pipeline.turn(Pipeline::pulls_moved)`.

**Tests** (`crates/gui/tests/dispatch_turn.rs`)
- `a_pulled_scroll_whose_dismiss_panics_still_moves_the_pointer`
  - Fails without: with the pull taken outside the turn, the handler's calls are 1 instead of 2.
- `a_frame_delivers_mail_in_a_turn`
  - Fails without: with `Scenario` delivering mail outside a turn, the test fails.
- `making_a_window_leaves_the_callers_current`
  - Fails without: a raw CURRENT switch put back into `FocusRoot::new` (a temporary PoC hook)
    makes it fail.
- `dispatch_rules.rs` test 5 (`a_nested_input_to_another_window_leaves_this_windows_focus`) was
  moved to `other.act(..)` in a second Scenario.

## Decision 2: one arbiter, total over unwinds; local catches removed, with a lint

**Change**
- `TELLING` holds the first panic of the dispatch.
- `raise` keeps the first panic and drops later ones (`Then::Kept`, `Lost`, `Again`). Outside a
  turn it raises at once.
- Losing payloads are dropped outside the arbiter's borrow, by `drop_quietly`. Each drop is under a
  catch of its own, for up to 8 rounds; after that the payload is leaked with `mem::forget` (an
  expect with a reason).
- `Close` no longer drops a held panic.
- After the work, the dispatch's closing `flush_unbatched` also runs under the arbiter.
- Loops over user code use `Gather` (`run`, `add`, `finish`). Each panic goes to the arbiter as it
  is caught, not after the loop. The loops that use it:
  - the runtime's `settle`, `flush` and first-run loops;
  - `unmount`, `each_to_completion` and `run_post`;
  - mailbox drains, per value;
  - timers (`advance_to`, `run_due_timers`);
  - `members::end_pass`.
- `attempt` returns `Failed` (`report`, `dismiss`, `message`, `go_on`). `contained` and `go_on`
  are the other two exits.
- Removed local catches:
  - the `Root::resolve` render catch that resumed its own panic;
  - the mailbox's own first-panic-then-resume;
  - the `catch_unwind` calls in the check, `layout/write.rs`, devtools and `Drop for Root`.
    These now use `attempt` with `dismiss` or `go_on`.

**Tests**
- `dispatch_turn.rs`:
  - `mail_drains_past_a_panicking_handler_and_the_first_panic_stays_first`
    - Fails without: without the per-value `Gather`, `seen` is 1 instead of 2.
  - `a_later_payload_that_reaches_the_gate_as_it_drops_is_dropped_quietly`
    - Fails without: dropping the payload inside the borrow gives "RefCell already mutably
      borrowed".
  - `a_hooks_panic_before_a_renders_stays_first` (Opus PoC A)
    - Fails without: with the round-14 shape (the outermost overwrite, and resolve resuming its
      own panic), "render" wins over "hook".
- `dispatch_rules.rs`: `the_first_panic_in_time_goes_on`,
  `effects_a_panicking_batch_left_run_within_the_dispatch` and
  `a_nested_dispatch_keeps_each_windows_own_and_the_first_panic` all pass.
- Lint `dispatch_kinds.rs` `catching_lives_in_the_engine`:
  - It counts `catch_unwind(` and `resume_unwind(` in every gui source file outside `engine.rs`
    and `engine/`.
  - It must equal the reviewed list `CATCHES` exactly: a new catch fails it, and so does a listed
    one that has gone.

**Lint allowlist `CATCHES`** (file, count, reason)

| File | Count | Reason |
|---|---|---|
| `compositor/thread.rs` | 3 | The render thread. No UI turn runs there; its own panic becomes the thread's failure, told to the UI. |
| `list/view.rs` | 1 | A list's worker thread. A build job's panic goes back as its result. |
| `canvas/planner.rs` | 1 | The canvas planner's pool thread. A plan's panic goes back as its result. |
| `testing.rs` | 2 | The seeded test harness. It names the seed of a failing run, then lets it fail. |
| `holder.rs` | 1 | F1, ADR-0028. A holder's release while a panic unwinds; its own panic is dropped. |
| `component.rs` | 1 | F1, ADR-0034 S3. A check's cold build that panicked, raised as its string. |
| `app.rs` | 1 | F1, ADR-0034 S3. The debug check's verdict on a cold build that panicked, raised as its string. |
| `compositor/replay.rs` | 1 | A test fixture (the replay's, ADR-0033). A replay that panics, reported as its message. |

## Decision 3: window context captured where scheduled and restored where it runs

**Change**
- The window current lives in a private module `cx` in `focus.rs`: `CURRENT`, `ENTERED`,
  `current`, `current_window`, `enter_window(root, scheduled, &Entering)`, `Entered` and
  `forget`.
- `Entering(())` can only be made by `engine::turn` and `Here::within`, so nothing else makes a
  window current.
- `FocusRoot::new` does not switch the current window, and `enter()` was removed. `close()` calls
  `cx::forget`.
- `engine::here()` captures `Here` at the place work is scheduled:
  - in `Timer.here`;
  - in `Effect::new`;
  - in `mailbox`, for its handler.
- `Here::within` enters with `scheduled = true`, which always puts back the window current before.
- At the top, a turn's window stays current. Inside another turn, the guard puts back the outer
  window.

**Tests**
- `dispatch_turn.rs`:
  - `a_timer_runs_in_the_window_that_scheduled_it`
  - `an_effect_runs_in_the_window_it_was_made_in`
  - Fails without (both): with `Here` removed, the effect or timer runs in the wrong window and
    the probe reads `Some(true)`.
  - `making_a_window_leaves_the_callers_current`: see decision 1.
- Lint `dispatch_kinds.rs` `the_window_current_is_written_by_the_guard_alone`:
  - In `focus.rs`, every `CURRENT.` use must be inside `mod cx`.
  - No other file names `focus::CURRENT`, or names `CURRENT.` together with `FocusRoot`.

## Decision 4: what ungated user code does to the turn; a render panic never drops input

**Change**
- Applies to renders, getters, bindings (`Value::Bound`, `TabStop::Bound`), a drawing's `make`,
  an a11y label's bound text, row recipes and `Derive`. These run inside a render or a layout.
- `Root::resolve` and `Pipeline::lay_out` use `attempt`. On failure, `Root::failed` runs:
  - inside a turn: report first, then poison;
  - outside a turn: poison first, then report.
- `refresh` keeps the frame stale while the root is poisoned (`stale = root.is_poisoned()`), so
  the next input lays the frame out first.
- **Revised in this round (the props fix below):** a torn-down tree is not mounted again in the
  turn that failed. It stays down and empty for the rest of that turn, and the turn's input is
  routed into the empty frame. The next turn mounts the tree fresh from the state then current.

**Tests** (`dispatch_turn.rs`)
- `a_binding_panicking_as_input_lays_out_drops_no_input`: the move is routed, the frame is empty
  in that turn, and the next input lays out one node.
  - Fails without: before the `lay_out` attempt, the input was dropped.
  - Fails without (this round's version): with the turn check removed from `resolve_fresh`, it
    fails at line 292.
- `a_render_panicking_as_input_lays_out_drops_no_input`: the move is routed (pointer at 7,7), the
  frame is empty for the rest of the turn, and the next turn mounts one node.
  - Fails without: with the same-turn remount put back, it fails at line 356.
- `a_frame_a_render_could_not_build_stays_stale_for_the_next_input`.
- `a_tree_torn_down_is_not_mounted_again_in_the_turn_that_failed`: new, see the props fix.

## Decision 5: the harness site list is structural

**Change**
- The `sites!` macro in `turn.rs` defines both the enum `engine::Site` and `Site::ALL` from one
  table of 26 kinds:
  - input: Click, MouseDown, Measured, Drag, KeyDown, WindowKey, SecondaryClick, Hover,
    PointerMove, Wheel, FocusOnPress, PressFocuses, LongPress, Release, Touch, Ime, SpanClick;
  - answers and hooks: Dismiss, Reveal, ScrollLayout, ListLayout, LaidOut, AfterLayout;
  - scheduled: Callback, Timer, Mail.
- `call_out(site: Site, f)` takes the site kind. Every caller passes one:
  - each handler registration (`element.rs`: `in_owner`, `owned`, `answered`);
  - a span's click;
  - dismiss;
  - the scroll and list hooks;
  - a members watcher;
  - `Callback::call`;
  - timers and mail;
  - `run_post`.
- Fault harness `dispatch_kinds.rs`:
  - `const fn case(site: Site)` is an exhaustive match with no wildcard, so a new `Site` does not
    compile there until it has a case.
  - `KINDS` gained "mail".
  - `Step::Mail` sends through a thread-local sender.
  - `End` gained `ime` and `layers`.

**Tests**
- `sites_are_all_in_the_harness`: `Site::ALL` must be a subset of the kinds the script reaches.
- `a_panic_in_any_user_code_by_any_path_leaves_dispatch_as_without_it`: 542 cases pass.
- This is structural, not a revert-proof: a missing case is a compile error.

## Decision 6: commit is the only writer of engine signals (sealed writer)

**Change**
- `engine::Owned<T>` wraps a signal and exposes:
  - reads: `labeled`, `get`, `get_untracked`, `is_alive`, `made_in_fork`, `PartialEq`;
  - teardown: `dispose_quietly`;
  - one write: `put(v, &Commit)`.
- There is no raw `signal()` accessor.
- `Commit(())` has a private field, and only `engine::commit(|c: &Commit| ..)` makes one. A write
  outside a commit step does not compile, because Rust privacy makes `Commit` unconstructible
  elsewhere.
- In a debug build, `flush` asserts `!engine::in_commit()`, so an effect running mid-commit
  panics.
- Converted to `Owned`:
  - focus and its ring (`FocusRoot.focused`, `visible`);
  - `MODALITY`;
  - the `NodeFlags` fields;
  - `WindowSignals`: pointer, active, size, visible;
  - `REDUCED` (environment).
- Writers using `commit`:
  - `focus::set_focus` (focus, ring and modality in one step) and `engine_focus`;
  - interact's `write`, `set_hovered`, `set_pressed`, `set_focus`, `set_window_active`,
    `track_pointer` and `acts_by`;
  - the environment setters.

**Tests**
- This is a compile-time guarantee; there is no runtime revert-proof.
- `dispatch_rules.rs` `tab_publishes_focus_and_its_ring_at_once` checks that one step's writes are
  seen together.
- `reactive/tests.rs` uses `commit(|_| ..)`.

## The props fix (the coordinator's components.rs report)

**Failing test**
- `crates/gui/tests/components.rs`
  `a_panic_as_props_are_passed_leaves_the_childs_props_in_place`.

**Root cause**
- My earlier round-15 retry mounted a torn-down tree again in the same turn.
- That re-ran the parent over the same state (n = 13). The mount path compares no props, so it
  passed and gave the child `Touchy(13)`, props the update path had just panicked on.
- At n = 14, comparing 13 with 14 panicked again, and that turn failed.
- General flaw: re-running user code in the failed turn, over the same state, either fails again
  or passes by another path and keeps the state that was refused.
- The brief's decision 4 asked only to poison "as today" and to route the input.

**Fix**
- `engine/turn.rs`: `ThisTurn` identifies the dispatch under way by an id from `unique_id`, kept
  in `[Fresh] THIS_TURN: Cell<Option<u64>>`.
  - The id is set when the outermost dispatch opens and cleared when it closes.
  - It allocates nothing. A first version used `Rc<()>`, which allocated 16 bytes per input and
    failed `interaction.rs` `hovering_a_part_reruns_only_its_paint_binding`; it was replaced.
  - A fork's ids come from a block of its own.
  - Outside a turn, `is_now` is always false.
- `component.rs`:
  - `Root.down` records the turn in which `poison` tore the tree down.
  - `resolve_fresh` returns `Element::Empty` while that turn still runs, and mounts fresh in any
    later turn (or outside a turn, as at HEAD).
  - `Root::resolve` no longer retries: on failure it calls `failed`, then returns
    `Element::Empty`.
- `app.rs` `Pipeline::lay_out`: the second pass is kept, but it now lays out the empty tree as a
  whole, so routing never sees a half-finished layout. Docs updated.
- ADR-0015 rule 6 was rewritten to match.

**Tests**
- `components.rs` passes, 20/20.
  - Fails without: with the same-turn remount put back, it fails at `components.rs:703` with
    "13 is not compared".
- New `dispatch_turn.rs` `a_tree_torn_down_is_not_mounted_again_in_the_turn_that_failed`:
  - No setup runs again in the failed turn, the frame is empty, and the next turn mounts once.
  - Fails without: with the same-turn remount put back, it fails at lines 375 and 402.
- `component/tests.rs` `a_sibling_whose_setup_panics_..`: back to the HEAD expectations (the
  whole tree is down; `a` mounts again in the next turn).

## Results (2026-11-26)

**Passing**

| Suite | Plain | `GUI_COLD_CHECK=1` |
|---|---|---|
| components | 20/20 | not run |
| dispatch_turn | 12/12 | not run |
| dispatch_rules | 7/7 | not run |
| dispatch_kinds | 4/4 | not run |
| dispatch_faults | 1/1 | not run |
| compose_alloc | 3/3 | not run |
| interaction | 39/39 | not run |
| shown_frames | 27/27 | 27/27 |
| presented_routing | 7/7 | 7/7 |
| layers | 12/12 | 12/12 |
| primitives (all targets) | pass | not run |
| shadcn lib | pass | not run |

**gui lib** (`cargo test -p gui --lib`)

| Run | Passed | Failed |
|---|---|---|
| Plain | 1182 | 3 |
| `GUI_COLD_CHECK=1` | 1183 | 2 |

- The failures:
  - the sibling test (in both runs; fixed since, passes);
  - `compositor::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays` (in both
    runs);
  - `compositor::replay::a_recorded_live_run_replays_to_the_same_frames_and_handler_calls`
    (plain run only).
- The two replay tests are the scroll agent's. Live and replayed scroll offsets differ (1131.37
  against 1127.72). The panic printed is the render-thread fault the test injects on purpose, not
  a UI resolve.

**Failing, not in my files**
- `shown_reads`, 2 failing, plain and cold. Both are in the scroll agent's in-progress rework:
  - `input_reads_geometry_only_through_what_was_shown`: `interact.rs:1731` `scroll_by` reads
    `laid_scroll`.
  - `every_allowed_function_still_reads_geometry`: `add` and `set_scroll` are listed but no longer
    read geometry.
- `process_state`, 4 failing:
  - `primitives/src/tooltip.rs`: `CLOSERS_DROPPED`, `Closer.close` and `OPEN`, another agent's
    work;
  - `holder.rs`: `Counted` and `Bomb`, F1's.
  - My new `TURNS` id kind is not flagged.
- clippy (`-D warnings`) stops at others' errors:
  - arithmetic lints in `compositor/scroll.rs`, `outbox.rs`, `replay.rs` and
    `compositor/tests.rs`;
  - a derivable impl in `edit.rs`.
  - Nothing was reported in my files, but the test targets were not reached.
- fmt: my files are clean. The remaining diffs are F1's check lines in `app.rs` (lines 1088, 1095
  and 2022), the compositor files, `interact.rs`, `r14.rs`, `verify.rs` and `fork_doom.rs`.

## Left open

The two gaps listed here before are now closed: see "Round 15b" at the end. Nothing else is
left open in my area.

## Files I changed this round

**gui source**
- `crates/gui/src/engine/turn.rs` (new) and `crates/gui/src/engine.rs` (the module and its
  re-exports)
- `crates/gui/src/focus.rs`, `environment.rs`, `interact.rs`, `app.rs` (the turn entries,
  `refresh` and `lay_out`; not F1's `check_cold`)
- `crates/gui/src/component.rs`, `mailbox.rs`, `clock.rs`, `reactive/effect.rs`,
  `reactive/runtime.rs`, `members.rs`, `layout/write.rs`, `devtools.rs`, `element.rs`, and the
  gates in `scroll.rs`, `layer.rs` and `virtual_list.rs`

**gui tests**
- `crates/gui/src/component/tests.rs`, `crates/gui/src/reactive/tests.rs`
- `crates/gui/tests/dispatch_turn.rs` (new), `dispatch_kinds.rs`, `dispatch_rules.rs`

**Docs**
- `docs/adr/0015-gui-runs-on-three-threads-timed-by-presentation.md`, rules 1-7

# Round 15b: the two gaps closed, and F1's reports

## (1) Effects and cleanups are Sites, with a harness case for every path

**Change**
- `engine::Site` gains `Effect` and `Cleanup`, in the same `sites!` table, so `Site::ALL` and the
  harness's exhaustive `case` both carry them.
- New gate `engine::reach(site, f)` (`engine/turn.rs`). Inside a turn it does what `call_out` does:
  catch, send the panic to the arbiter, run the queued effects, answer `None`. `call_out` is now
  "no fork, then `reach`".
- `reach` does not ask whether a fork is running. The runtime already decides whether a fork runs
  an effect (a cold frame runs none), and this keeps fork behaviour unchanged.
- Every effect run passes through it (`reactive/runtime.rs` `run_effect_body`), and so does every
  cleanup (`settle`, which every cleanup path reaches). That covers:
  - before a rerun;
  - an owner disposed;
  - an instance unmounted (`on_unmounted` is an `on_cleanup`).
- The `Gather` loops stay. They order panics outside a turn, and inside one they are the outer
  layer.

**Harness** (`tests/dispatch_kinds.rs`)
- `case` maps `Site::Effect => "effect"` and `Site::Cleanup => "cleanup"`.
- A new `RUNTIME_PATHS` list holds one case per path. The clean Scenario run must reach every one.
- Fixture and script additions:
  - `Step::Effect`: an effect made in a turn's own work, its first run there, with a cleanup.
  - `Step::Dispose`: that effect disposed, then `E disposed`.
  - A component shown while `shift`. Its setup's effect runs first after the render, and it has two
    `on_unmounted` cleanups.
  - An effect that reads `shift` and is rerun by the user's write. The act then logs `S wrote`.
  - The flag effects are labelled as reruns in an engine commit's flush, with A's cleanup before a
    rerun.
- The "after" calls give each path a continuation the harness can see if a panic drops it.

**Fail-without.** In one run I turned off the effect/cleanup containment: the gate for `Effect`
and `Cleanup` stopped catching, and the three runtime loops (flush, first runs, settle) stopped
catching. Failing harness cases per path (`/tmp/m10/r15b-poc2.txt`):

| Path | Failing cases |
|---|---|
| E effect first in a turn | 4 |
| C effect first in a setup | 4 |
| S effect rerun by a user's write | 8 |
| A effect rerun in a commit's flush | 79 |
| A cleanup before a rerun | 80 |
| C cleanup unmount | 4 |
| E cleanup dispose | 4 |

- 253 cases differed in total. The edits were restored.
- In a first run, before I added the continuations, three paths showed 0 failing cases: nothing
  came after them in their turn, so a dropped continuation was invisible. That is why the "after"
  calls were added.

## (2) A failing component does not blank the window (ADR-0015 rule 6, rewritten)

**Decision.** The user-visible goal decides it: a panic of user code in a render or a layout costs
only the piece that failed. References:
- **Chrome** keeps the page when a script throws, and goes on with the event loop.
- **Flutter** `ComponentElement.performRebuild`
  (`references/flutter/packages/flutter/lib/src/widgets/framework.dart`, the `catch` around
  `build()`): an `ErrorWidget` takes the place of the one element that threw, its state is kept, and
  it is rebuilt when next marked.
- **React** unmounts the whole root on an uncaught render error. That is the failure this rule
  avoids.

We go further than Flutter: the failing piece keeps its **last good output**, not an error box. A
render and a props comparison are pure, so the last output is still a true view of the instance's
state. Its handlers still answer, so the window looks and acts as before, as Chrome's page does
after a throw.

**Mechanism.** In a turn, through `component::contain`, recorded as a `Fault` in a `[Fork]` list:
- **Render** (any instance, the root included):
  - `render()` runs the render under `attempt`;
  - on a panic, the render scope is disposed and the instance keeps its last `raw` and `output`
    (nothing before its first render);
  - it renders again when what it read before the panic changes.
  - List rows and a `Derive` run inside a render, so they are covered too.
- **Props compared:** `c.mount.update` runs under `attempt`. On a panic the child keeps its props
  and output. The next props passed reach it, and it is never mounted again for this.
- **Setup:** `mount_child` runs under `attempt`. On a panic the half-made instance alone is torn
  down and its slot shows nothing. The slot mounts again when the parent's output is next expanded.
- **Layout bindings:**
  - `BoundRun::eval` (`Value::Bound`) and `Tracked::get_over` (bound text, a drawing's `make`) run
    under `attempt`;
  - on a panic they hold what they last gave (nothing before their first value), counted in
    `HELD`;
  - a bound Tab stop (`TabStop::get`) that panics answers the default, a stop.
- **Cold check:** a held fault has no oracle, because a build from nothing panics the same way. So
  `Root::check` returns `Skipped` while `holds_faults()` (`FAULTS` non-empty, or `HELD > 0`).
- **Outside a turn, and in a fork:** the panic goes on to the caller and the root is torn down, as
  before. An engine panic inside a resolve or layout keeps the round's down-for-the-turn fallback.

**ADR.** Rule 6 of ADR-0015 is rewritten with this decision, the references and the test list.
Rule 7 now lists the effect and cleanup kinds and `RUNTIME_PATHS`.

**Tests** (`tests/dispatch_turn.rs`)
- `a_root_render_that_panics_keeps_the_window_as_it_was`
- `a_render_panicking_as_input_lays_out_drops_no_input`: the window as it was, plus the move routed.
- `a_failing_component_keeps_its_last_output_and_the_rest_draws`: `["a 0", "b 1"]` in the same
  frame.
- `a_props_comparison_that_panics_leaves_the_child_as_it_was`: `["parent 13", "child 1"]`, then
  `["parent 14", "child 14"]`, one setup.
- `a_child_whose_setup_panics_leaves_its_slot_empty_and_the_rest_drawn`
- `a_bound_text_that_panics_keeps_what_it_gave_and_the_rest_draws`
- `a_binding_panicking_as_input_lays_out_drops_no_input`: width stays 100.
- `a_bound_tab_stop_that_panics_drops_no_tab`
- `component/tests.rs` `a_sibling_whose_setup_panics_is_torn_down_alone` replaces the old
  test that took the root down.
- `components.rs` `a_panic_as_props_are_passed_leaves_the_childs_props_in_place` passes. Its
  name now describes exactly what the code does.

**Fail-without.**
- With `contain` and `contain_binding` forced to pass the panic on, all 8 `dispatch_turn` tests
  above fail: 8 passed, 8 failed.
- With containment back on, all 16 pass.

## F1's reports

**The 4 cold failures**
- The tests:
  - `a_panicking_effect_leaves_the_runtime_consistent`
  - `a_panicking_cleanup_leaves_none_after_it_unrun`
  - `a_panicking_deferred_effect_leaves_none_after_it_unrun`
  - `an_observer_that_panics_at_a_registration_leaves_the_surviving_registry_empty`
- Cause: F1's full run fell inside the window of my temporary fail-without edit for (1), which made
  the three runtime loops stop catching. The edit is restored (no `POC_R15` left).
- All four pass, plain and with `GUI_COLD_CHECK=1`.

**HELD in process_state**
- `HELD` is a count with no identity. It is listed in `process_state.rs` `COUNTS` with its reason.
- `fork_entries_hold_no_shared_state_and_mint_no_identity` passes.

**clippy**
- The unused `mut` at `runtime.rs:2160` was from the same temporary edit, and is gone.
- The type complexity at `component.rs:1060` is fixed with a `Faults` type alias.
- The `thread_local!` at `dispatch_kinds.rs:139` (MAIL, and EFFECT) is replaced by a `Ctx` value
  passed through `apply`, `devtools` and `Window`.
- `cargo clippy -p gui --all-targets -- -D warnings -A dead_code` reports nothing in my files.
- The only remaining reports are F1's:
  - `fork_owns_only_its_own.rs` (`let _` on a `#[must_use]` value, lines 57, 124 and 144);
  - dead code at `engine.rs` lines 113 and 133 (`Entry::slot`, `Piece::slot`), which is why I ran
    with `-A dead_code`.

## Results (15b, 2026-11-26, final tree)

**Passing**

| Suite | Plain | `GUI_COLD_CHECK=1` |
|---|---|---|
| dispatch_kinds (harness with every `RUNTIME_PATHS` case) | 4/4 | not run |
| components | 20/20 | 20/20 |
| dispatch_turn | 16/16 | 16/16 |
| dispatch_rules | 7/7 | 7/7 |
| layers | 12/12 | 12/12 |
| presented_routing | 7/7 | 7/7 |
| shown_frames | 27/27 | 27/27 |
| dispatch_faults | 1/1 | not run |
| interaction (zero-allocation hover budget included) | 39/39 | not run |
| shown_reads | 4/4 | not run |
| primitives (all targets) | pass | not run |
| shadcn lib | 47/47 | not run |

**gui lib**
- Plain: 1196 passed, 1 failed.
- `GUI_COLD_CHECK=1`: 1196 passed, 1 failed.
- The one failure in both runs is the scroll agent's
  `compositor::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays`.

**process_state**
- 14 passed, 1 failed.
- `no_static_holds_state_unregistered` fails on F1's `engine/r14.rs` `MARKERS_DROPPED` and
  `HOOK_WROTE`. `HELD` passes.

**fmt and clippy**
- fmt: my files are clean.
- clippy: nothing in my files. The remaining reports are F1's: `fork_owns_only_its_own.rs` and the
  dead code at `engine.rs:113/133`.

**F1's mid-run tree.** One integration run hit F1's in-progress `Parts` change. Four cold-check
`components.rs` tests failed with a fork "Runaway" drain fault. They passed both before and after
that window with my code unchanged, so the failure was not from my changes.

## Files changed in 15b

- `crates/gui/src/engine/turn.rs`: `Site::Effect`, `Site::Cleanup`, `reach`.
- `crates/gui/src/engine.rs`: re-export of `reach`.
- `crates/gui/src/reactive/runtime.rs`: the effect run and cleanups go through `reach`.
- `crates/gui/src/component.rs`: `Fault`, `FAULTS`, `HELD`, `contain`, `contain_binding`,
  `hold`, `holds_faults`, the render/props/setup boundaries, the `Root::check` skip, and the docs.
- `crates/gui/src/layout/binding.rs` (`Tracked`, `BoundRun`), `crates/gui/src/layout/patch.rs`
  (the two callers), `crates/gui/src/element.rs` (`TabStop::get`), `crates/gui/src/app.rs`
  (the `lay_out` doc).
- `crates/gui/tests/dispatch_turn.rs`, `crates/gui/tests/dispatch_kinds.rs`,
  `crates/gui/src/component/tests.rs`, `crates/gui/tests/process_state.rs` (the `HELD` entry).
- `docs/adr/0015-gui-runs-on-three-threads-timed-by-presentation.md`: rules 6 and 7.
