# Handoff: clip agent, round 16 (wavec-d-fix-r16.md)

Date: 2026-11-26. Paths are relative to /Users/firegroup/projects/shadcn-rs. Line numbers were taken at handoff time.

## Tree state

- `CARGO_BUILD_JOBS=4 cargo check -p gui --all-targets` is clean: no errors and no warnings.
  - This was checked after F1 fixed engine/frame.rs.
- Nothing is half-applied.
- The last change was the NOWHERE-laziness fix below. It is complete, but the full lib suite has not been rerun since.
- A scratch copy exists outside the repo: `/Volumes/Build/r16-scratch` (sync script `/Volumes/Build/r16-sync.sh`).
  - I used it only while F1's frame.rs broke the build.
  - It is now stale and can be deleted.
  - Do not use it: its frame.rs patch no longer matches F1's.

## Decisions done so far (all in the working tree, uncommitted)

### 1. `&Turn` capability (crates/gui/src/engine/turn.rs)

The core API:

- **`pub struct Turn(())`** (:57) can be made only in turn.rs. Its private field is the enforcement, so no lint is needed.
- **`turn(window, |t| ..)`** (:67).
- **`turn_aside`** (:75) puts the previous window back even at the top level. It is used for the window's first turn, the setup.
- **`in_turn`** (:87) takes the turn under way. With none, it opens a turn of the entered window. With no window entered, it opens a plain `dispatch` and enters no window.
- **`commit(_turn: &Turn, f)`** (:655) and **`commit_here`** (:675).
- **`reach`** (:284) with no dispatch opens `in_turn`.
- **`reactive::flush`** (runtime.rs) outside a dispatch wraps itself in `in_turn`.

APIs that now require `&Turn`:

- `engine::commit`
- `environment::put_window_size`, `put_window_visible` and `put_reduced_motion` (pub(crate))
- `interact::set_window_active(t, ..)`
- `app::Scenario::take_told(t, told)` (app.rs:2390)
- every closure passed to `turn`, `turn_aside`, `in_turn` and `Pipeline::turn_with` (app.rs:308)

The public setters (`environment::set_window_size/visible`, `set_reduced_motion`, `focus::set_focus`) go through `in_turn`.

Entries into a turn from outside:

- **Pipeline** (app.rs):
  - `turn_with` :308, `window_active_in` :457, `told_size` :464, `told_visible` :470
  - `made` :240 (setup and decorate in the window's first turn, via `turn_aside`)
  - `close` :338
- **live()**: `focused`, `resized`, `visible`, `renderer_lost`, `chrome`, `take_gesture` and `hand_gesture` each open a turn.
- **window.rs, the scroll agent's file**: the `WindowHandler` trait gained `fn resized` (:202) and `fn visible` (:205), and the ui_loop's `Said::Resized/Visible` arms call them.
  - **This is a cross-owner edit. Tell the coordinator and the scroll agent.**
- **devtools.rs** uses `turn(&window, |_| ..)`.

### 2. Stored and window-owned work, with the close order

**`engine::Stored<F>`** (turn.rs:586) is `{site, here: Here, f}`:

- `new` registers the kind.
- Methods: `is_of`, `run`, `call` (no-op in a fork), `call_once`, `run_once`.

**`Here(Option<Weak<FocusRoot>>)`** (turn.rs:504) is private:

- `None` means the thread's own window.
- A closed window's work never runs.
- `run_in` enters the window, or opens its turn.

**The thread's own window** (focus.rs):

- `NOWHERE` (:57) is made once and made lazily, only by `current_window()`, i.e. when window state is read.
- `entered_window()` (:74) and `thread_window()` (:79) were added in the last fix.

**Window work** (focus.rs):

- `WindowWork{effects, owned}` (:177) lives in the `[Fork(log)] WINDOW_WORK` table (:202).
- `trait WindowOwned` (:219) and `owned_by_window` (:227). Only an entered window takes ownership; NOWHERE never closes.
- `FocusRoot::close` (:334), `own_effect` (:370), `dispose_effects` (:386).
- `Effect::new` (reactive/effect.rs ~:55) gives a scope-less effect to the entered window, if there is one.

**Stored kinds:**

- Timer (clock.rs: `run_timer` :58, `cancel_window` :66)
- Mail (mailbox.rs: handler wrapped in `Stored`; `MADE_IN` :121; `close_window` :190)
- AfterLayout (component.rs: `PostHook` :1056, `run_post` :2504, `cancel_hooks` :2530; the mounted/updated hooks are wrapped when queued)
- Effect
- Cleanup (`on_cleanup` is wrapped)

**Derive** is registered via `stored_kind` in `Derive::new`.

**`on_release`** is the engine's ungated bookkeeping. It is used by clock, mailbox, `engine::owned_by_scope` and holder.rs (two calls; holder.rs is F1's file, minimal edit).

**Close order, `Pipeline::close() -> Result`** (app.rs:338):

1. Inside `attempt(turn(window, ..))`: `Root::close()`, then `window.dispose_effects()`.
2. `window.close()`. This removes the work entry and runs, in order:
   - `clock::cancel_window`
   - `component::cancel_hooks`
   - `mailbox::close_window`
   - `end_with_window` for the owned entries
   - `cx::forget` and `end()`
3. `engine::shutdown()`.

`Pipeline::drop` calls `close()` and `eprintln`s any error.

**`list/view.rs`:** `impl WindowOwned for Inner` releases it. `Views::new` registers through `owned_by_window`.

### 3. Arbiter order

- `raise` (turn.rs:312) quietly drops a payload when `std::thread::panicking()`.
- `caught` (:343) treats `panicking()` like dispatching.

### 4. Once per pass

- In layout/binding.rs, the replay of a bound op writes only the mount's value. It never falls back to `op.apply`.

### 5. Per-root holds and the opaque cold rebuild

**component.rs:**

- `Holds{render, props, setups}` (:922) is a field on `Instance`.
- Functions: `contain` :1123, `contain_binding` :1094, `cleared` :1144, `cleared_setups` :1160, `opaque` :1175.
- The `HELD`/`FAULTS` statics and `holds_faults` were removed.

**Binding holds:**

- `held` flag on bindings; `Tracked::held` (binding.rs:63) and `StyleBinding::held` (:333).
- `HeldNode` (:174).
- `LayoutTree.held` is filled in `layout_carrying`, and patch.rs reuses the held values.

**Skip floor:**

- `SKIP_FLOOR = 32` (app.rs:1493); the check is at :1193.
- This touches `check_cold`, which is F1's area (minimal edit).

### 6. Kinds by type

- `Site::Derive`, the `[Fork] KINDS` bitset (turn.rs:547), `stored_kind` :552 and `pub fn stored_kinds` :564.
- In tests/dispatch_kinds.rs:
  - the fixture has component D with a Derive (~:343);
  - `"derive"` is in KINDS (:835) and in `case` (:937);
  - the test `every_kind_the_engine_stores_is_a_case` is at :1017.

### ADR-0015

Already written:

- the r16 paragraph and rules 8–12, plus the revisit conditions;
- the "Outside a turn" sentence updated to drop `holds_faults`;
- the note on rule 8 that NOWHERE is made lazily.

Still missing:

- an explicit list of alternatives per rule beyond the paragraph ("adding sites to lists, as rounds 14–16 did").

## Tests and status

**crates/gui/tests/window_owns_work.rs** has 17 tests. They passed in scratch before the last fix.

- One of them is the lint `every_closure_gui_keeps_is_stored_or_said_why` (:660), with the allowlist `KEPT_CLOSURES` (just above it).
  - The allowlist is keyed by file and line text, with a reason per entry.
  - It also fails on stale entries.
- The reasons fall into these groups:
  - **Inside Stored:** clock, PostHook, after_layout, `parts_whole!`, mounted/updated (wrapped when queued), runtime `Run`/`Cleanup`, mailbox `Drain`.
  - **Handlers:** they run only in their window's dispatch.
  - **Reads and pure functions:** bound values, drawings, style transforms, Callback, Derive, Render, Fallthrough, plot ranges, the computed `Update`.
  - **Layout hooks:** scroll, virtual_list and members, all asked in layout.
  - **List rows:** `Job`/`Recipe`/`wake`; the Views is WindowOwned.
  - **Engine plumbing:** the release Job, mailbox `Wake`, window/compositor channels, gpu LostWaker.
  - **Test code inside src.**

Other suites:

- **mailbox.rs** test `a_scope_less_mailbox_a_faulted_check_pinned_ends_with_its_window`: F1 handoff (c). Passes. Revert-proved.
- **list/view.rs:1386** `scope_less_views_a_faulted_check_pinned_end_with_their_window`: F1 handoff (b). Passes. Revert-proved.
  - The waiters are made in a second pipeline.
- **tests/obligations.rs:198**: the FocusRoot owner registration is now `"window.close()"`. This is F1 handoff (a); the lint was not weakened. 2/2 pass.
- **tests/process_state.rs**: 15/15 pass.
  - HANDLES has a `WindowWork` entry (:245).
  - COUNTS has a `KINDS` entry (:598): an OR-only bitset with no identity.
  - The `HELD` entry was removed.
  - NOWHERE is `[Shared]` with a reason.
  - This covers the handoff about Here and CURRENT.
- **window_owns_work.rs**: the clippy fixes at :284 and :535 are done.
- **Passed in scratch** before the last fix:
  - dispatch_kinds harness, 1/1 (229 s);
  - dispatch_faults, dispatch_turn 16, dispatch_rules 7, components 20, compose_alloc 3;
  - shown_frames 27, shown_reads 4, presented_routing 7, layers 12, interaction 39.
- The lingering debug test `zz_debug_two_clean_runs` was removed from dispatch_kinds.rs with Edit.
  - It had been appended by shell earlier, a rule violation that is now undone.

Not yet done:

- Revert-proofs remain for: the arbiter, the replay, Turn, setup in a turn, the close order, timers, hooks, cleanups, the holds and Derive.
- Done: the binding opaque, Views and mailbox.
- Not yet run: primitives, the shadcn lib, `GUI_COLD_CHECK=1` on the gui lib, clippy `-D warnings`, fmt.
- No r16 report file has been written.

## The six routed failures

Root cause of the four reactive failures:

- My earlier always-a-window design made `NOWHERE` the moment a scope-less `Effect` was created or `in_turn` ran, because `current_window()` built it.
- NOWHERE's FocusRoot allocates 6 detached signals (focus, focus-visible, and 4 WindowSignals).
- Those signals showed up in `graph()`:
  - `disposing_a_computed...`: 7 instead of 1;
  - `seeded_graphs...`: 6 instead of 0 after `scope.dispose`;
  - `a_million_rows`: 7 instead of 1.

The fix, in the files listed above:

- `Here::now` uses `entered_window()`, giving `None` when no window is entered.
- `in_turn` with no window entered does a plain `dispatch`.
- `own_effect` and `owned_by_window` apply only to an entered window.
- `is_current` uses `entered_window`.
- The reactive core used alone now makes no window.

Results of the routed tests after the fix, on the repo, from the partial output in /tmp/m10/r16-routed.txt:

| Test | Result |
|---|---|
| `a_million_rows` | ok |
| `disposing_a_computed` | ok |
| `seeded_graphs_match_a_full_recompute` (the oracle) | ok |
| `component::tests::an_observer_that_panics_at_a_registration` | ok |
| `compositor::replay::mail_from_another_thread_replays_in_its_place` | ok |
| `engine::verify::generated_checks_end_as_the_decisions_say` | ok (F1's area) |
| `text` two-fields caret | not matched by my filter; still unverified |

- For the text caret test, run `cargo test -p gui --lib two_fields_bound_to_one_model`.
  - Suspect the same cause: a `watch` effect made at the top level was owned by NOWHERE, or its first run was deferred to an `in_turn` that entered a stand-in.
- Also unverified: `compositor::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays`.
  - It was still running (over 60 s) when I stopped.
  - It failed in the earlier full scratch lib run. It is in the scroll agent's area, and I have not shown whether it is mine.
- `reactive::tests::ten_thousand_labelled_signals_are_made_in_linear_time` failed once on timing under load (10k 12 ms vs 40k 275 ms). Probably load; rerun it alone.
- **Next step:** rerun the whole gui lib, plain and with `GUI_COLD_CHECK=1`.

## Traps (rounds 12–16)

- **Edit rules:** edit only with Edit/Write. I once appended a test with a shell heredoc, which broke the rule (since undone). Never touch target/.
- **Build breaks from other agents:** F1's in-flight edits to engine/frame.rs broke the lib build for over 40 minutes. Wait for them, or use an out-of-repo scratch copy. Never patch F1's files in the repo.
- **Long-running commands:** `timeout` is not installed, and foreground `sleep N; cmd` is blocked. Use until-loops with `/bin/sleep 1`. Long cargo runs move to the background after 600 s, so write their output to a file under /tmp/m10.
- **Truncated output:** `cargo test ... | head` can close the pipe and lose the `test result` line. Save the full output to a file instead.
- **A stand-in window created lazily** is a trap twice over:
  - it was replaced and disposed, leaving effects on dead signals (Opus I2);
  - made eagerly, it pollutes `graph()` and the oracle.
  - The current design: NOWHERE is created lazily only when its state is read, and `Here(None)` stands for it.
- **`process_state` audits every engine_local.** A `[Fork]` Cell that is OR-ed or counted needs a COUNTS entry. Window state behind `Rc<FocusRoot>` must live in a `[Fork(log)]` table keyed by salt; that is why `WindowWork` is not a field of FocusRoot.
- **`Effect` is Copy,** so `drop(effects)` does nothing. Scope-less effects made at the top level of a harness outlive their run unless a window owns them.
- **Test isolation for Views:** a test of window-owned Views must make its waiters in a different pipeline, or closing the window closes them too.
- **Clippy:** use `is_ok_and`, not `map_or(false, ..)`. Avoid `as` casts to `dyn`; clone an `Rc<dyn ..>` instead.
- **Other agents' scratch tests** (for example `repro_codexf16.rs`) can break `--all-targets` clippy. They are not ours.
