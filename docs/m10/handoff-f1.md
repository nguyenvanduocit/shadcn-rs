# F1 handoff after round 16 (ADR-0034), 2026-11-26

Brief: /tmp/m10/f1-fix-r16.md. Reviews: /tmp/m10/f1-codex-r16.md (Codex paseo agent
8968f814-7865-4aa4-8292-7059d23ebaa7; full repro code via get_agent_activity limit 1) and /tmp/m10/f1-opus-r16.md
(Opus repro code in the last assistant message of
/private/tmp/claude-502/-Users-firegroup-projects-shadcn-rs/39db7698-b1de-49e7-ab38-ae5d702e2229/tasks/ad85eaa41f1cc3057.output).
/tmp/m10/r16-opus-full.txt is the review of the clip work, not F1.

## Status

Before the stop order arrived, more than the `drop_each` edit had landed: decisions 1, 2, 3, the decision-4 code and
the decision-5 V2/V3 changes are all in the tree.
- `cargo check -p gui --all-targets` (CARGO_BUILD_JOBS=4) is clean, with no warnings.
- The last runs passed:
  - fork_owns_only_its_own: 12/12;
  - gui lib filtered to `engine:: component:: list::view holder::`: 177 passed, 0 failed, 2 ignored;
  - gui doctests: 31 + 7.

**Not yet run on the final tree:**
- the full gui lib, plain and with GUI_COLD_CHECK=1;
- gui integration tests: obligations (the new LastRc code is untested), process_state, fork_doom;
- primitives and shadcn lib;
- clippy;
- fmt on my own lines.

**Not done:**
- the decision-4 measurement (see below);
- the plan/ADR "Built so far" bullets for r16;
- the report.

## Tree, file by file (all edits via Edit/Write)

### crates/gui/src/engine/frame.rs: S2 revised, done
- `Fault.later: Vec<Fault>` at :53, with `Fault::new`.
- `struct Faults { first, runaway }` at :73, with `add`/`any`.
- Display prints "then (Phase of piece): msg" for each later fault. The tail reads "set aside (a runaway)" or "Everything else it made was still dropped".
- `drop_each(made, &mut Faults)` at :415 drops every box under its own catch and never stops early.
- `dispose` at :305 returns `Faults`:
  - it goes on to the fixed point past faults;
  - the result is dropped once `body_failed || doomed || faults.any()`;
  - it returns early only on a Runaway.
- Teardown at :242: only `faults.runaway` drains the rest and quarantines it, along with the stand-ins. `forget_result` runs if faulted and `out` is still held. A Switch fault is pushed to `later` when a first fault exists.

### crates/gui/src/component.rs: decision 2, done
- `Root { life: Rc<Life>, .. }`.
- `struct Life { id: Cell<Id>, ended: Cell<bool> }` at :1830. `Life::end` is idempotent and routes through `engine::dropped`; under a panic it uses `attempt` + `dismiss`.
- `impl WindowOwned for Life` at :1860 is a no-op when `is_cold()`.
- `Root::new` (#[track_caller], :1541):
  - in a fork, no registration;
  - with `reactive::has_owner()`: `owned_by_scope` with a Weak, which checks `!is_cold()`;
  - else `focus::owned_by_window(Weak<dyn WindowOwned>)`;
  - if that returns false: debug `no_owner()` panic at :1881.
- `Root::of_pipeline` at :1572 registers nothing; the pipeline closes it.
- `close()` calls `life.end()`. `Drop` calls `life.end()`. `resolve_fresh` returns Empty once `life.ended`.

### Other decision-2 files
- **crates/gui/src/focus.rs:** `owned_by_window` now returns `bool`. The clip agent later rewrote its body to use `entered_window()` (focus.rs:227), so NOWHERE, the thread's own window, takes no work.
- **crates/gui/src/app.rs:254:** `Root::of_pipeline(component)`.
- **crates/gui/src/component/tests.rs:**
  - `Root::new(` was replaced_all with `owned_root(`;
  - the helper is at :14: `Scope::detached().run(|| Root::new(render))`;
  - `a_root_with_no_owner_is_refused` at :21. Its payload is a `&str`, so it downcasts both `&str` and `String`.

### crates/gui/src/engine.rs: decisions 3 and 4, done
**Decision 3 (sealed logged values):**
- `pub trait ForkValue` (:1024) and `pub trait ForkPointee` (:1031), sealed by `#[doc(hidden)] pub mod value_seal`.
- `#[macro_export] fork_value!` at :1051:
  - `copy T` uses a const `is_copy` check;
  - `shared T` implements ForkPointee.
- `fork_value_audited!` (crate-only) at :1071, covering the scalars, f32/f64, () and TypeId.
- Blanket impls:
  - Option, pairs and Vec of ForkValue;
  - `Rc`/`Arc` of `ForkPointee`;
  - `ForkPointee for dyn Any`;
  - `impl<T: ForkValue> ForkPointee for T`.
- `ForkClone: ForkValue`. `fork_clone_by_clone!` also calls `fork_value_audited!`. The Rc/Arc ForkClone requires `T: ForkPointee`; Vec ForkClone requires `T: Copy + ForkValue`.
- Bounds on `ForkMap<K, V: ForkValue>` (:1664) and `ForkSlab<T: ForkValue>` (:2038), on every impl, and on `allocate`. The log_key.rs LogMut impls use `super::ForkValue`.
- Doc fixtures on ForkValue, 7 compile_fail cases:
  - Cell, RefCell, nested ForkSlab, nested ForkMap;
  - `ForkSlab<Rc<RefCell>>`, `Cell<Option<Root>>`;
  - `fork_value!(copy)` of a non-Copy type.
- Positive control: u8, a Copy row, `Rc<Closer>` via shared, `Option<(u8,u64)>`, `Rc<dyn Any>`.

**Decision 4 (inert values):**
- `Parts::INERT` assoc const at :1246 (default false), plus `fn whole` at :1254.
- INERT is set on:
  - Cell<Copy>, RefCell, Vec;
  - new VecDeque and BTreeMap impls;
  - Option, tuples of 2/3/4;
  - HashMap and HashSet (K, V inert and `!needs_drop::<S>()`);
  - the FreshValue blanket and `parts_whole!` (`!needs_drop`);
  - Weak, and `plain_parts!` (true; it includes String).
- Inert containers go whole via `whole()`. `Box<str>` is not inert: coherence conflicts with the FreshValue-for-Box blanket.
- Audited states:
  - scroll.rs State;
  - list/columns.rs State;
  - list/virtual_list.rs State;
  - focus.rs WindowWork and WindowFocus;
  - holder.rs MemoBox.
  NodeFlags, Bounds and verify `Made` come through `fork_clone_by_clone!`.
- Test types: r14.rs `Uncopied`; the engine.rs test `Val` at :4520.
- Downstream entry points:
  - crates/primitives/src/tooltip.rs:147 `gui::fork_value!(shared Closer);`
  - crates/shadcn/src/sonner.rs:217 `gui::fork_value!(copy Store);`

### crates/gui/src/engine/disposal_cost.rs: decision 4 measurement, written but never run
- New file, `#[cfg(test)] mod disposal_cost;` at engine.rs:53.
- `#[ignore]` test `a_million_entry_map_is_disposed_at_std_cost`. It covers `HashMap<u64,String>` (inert) and `HashMap<u64,Box<Fresh>>` (user Drop), with best-of-5 times and `crate::heap::allocations` counts.
- The import is `super::frame::in_cold_frame`, but `mod frame` is `#[cfg(debug_assertions)]` (engine.rs:48). A plain `--release` build does not compile it.
- The intended run was a release profile with debug assertions:
  `cargo test --config 'profile.measure.inherits="release"' --config 'profile.measure.debug-assertions=true' --config 'profile.measure.debug=false' --profile measure -p gui --lib disposal_cost -- --ignored --nocapture`
  I started it (a full build) and stopped it on the coordinator's order. No numbers yet.
- Target: inert within 1.2× of std, plus the per-box overhead.
- Reference: Codex measured 105.52 ms unoptimised for 1M empty Strings before INERT.

### crates/gui/src/engine/verify.rs: decision 5, done
- V3 `expect()` now models disposal going on past each fault: the first fault wins, and only a runaway stops. `Expected.faults` at :253 is compared with `1 + f.later.len()`.
- V2 `differential`:
  - new `[Fork(log)] HELD: ForkMap<u64, Option<Rc<dyn Any>>>` at :491 and `struct Flagged` at :495;
  - the Teardown probe does `HELD.entry_mut(1)`, then parks `[boom, views, again]` (pins) or `[views, boom, again]`, so there are two faults;
  - at `DropViews`, `HELD.forget(&1)` runs, and the step pushes "held strong N dropped B".
- I first added an explicit `ScrollHandle::scroll_to` in the check's render. Rejected: the render-write guard panics (a render may not write the scroll offset). The list's own scroll and list state are written by every check's layout anyway, so the doc says that instead.

### crates/gui/src/engine/r14.rs and list/view.rs: tests updated for S2
- r14.rs:
  - `overlay_drops` now asserts all 0..8 are dropped once;
  - `a_fresh_vec_whose_two_drops_panic...` asserts `[1, 2]` and the "then (Disposal of PENDING): value 2's drop" text.
- crates/gui/src/list/view.rs, test `scope_less_views_a_faulted_check_pinned_end_with_their_window`. This is the clip agent's file; I made a targeted test-only edit. The clone is now pinned with `std::mem::forget(Rc::clone(&old))`, under `#[expect(clippy::mem_forget)]`, instead of a faulted check (which no longer pins).
- `live_views_a_faulted_check_pinned_end_with_their_owner` (view.rs ~:1340) still passes. Its doc still says "quarantined"; it should be checked and reworded.

### crates/gui/tests/obligations.rs: decision 2 lint, written, never run
- `Root` is now Owner, with registration `crate::engine::owned_by_scope(move || {` in component.rs.
- New `Class::LastRc` (:60): a forbidden listing.
- `drop_body` (:537) and `releases_live` (:558): a Private/Bookkeeping drop whose body contains `dropped(` or `when_live(` is flagged.
- Fixture cases L, Q and Fine sit in `the_lint_catches_unlisted_gone_and_misclassified_drops` at ~:826.

### crates/gui/tests/fork_owns_only_its_own.rs: repros
- r15 Root tests now build roots via `root_in(gui::Scope::detached())` (:221) or `Scope::detached().run(..)`.
- r15-5 was renamed `a_keys_failed_drop_still_drops_its_value_once` (:195) and asserts the value is dropped once.
- New r16 tests. Each failed before its fix:
  - `a_logged_maps_copy_of_a_live_value_ends_after_a_fault` (:246, Opus 1);
  - `a_scroll_shadow_pins_no_live_callback_after_a_fault` (:267, Opus 2);
  - `a_fork_cell_pointed_at_a_live_value_lets_it_go_after_a_fault` (:290, Opus 3);
  - `a_standalone_root_a_faulted_check_held_unmounts_with_its_owner` (:311, Codex 2);
  - `a_root_a_runaway_set_aside_unmounts_with_its_scope` (:357, Codex 2 under a runaway via `Again`);
  - `a_logged_handle_starts_each_check_from_live` (:386).
- Codex 1a/1b were first written as runtime tests and failed (at :402 and :416, logged in /tmp/m10/f1-r16-progress.txt). They are now compile errors, so they were replaced by the ForkValue fixtures.

### Deleted
- crates/gui/tests/repro_codexf16.rs, deleted with rm on the coordinator's explicit order.

### docs/adr/0034-a-check-switches-worlds-without-running-app-code.md: S2/S4/S7/S9 diffs written
- S2 rewritten (:79), citing the std drop_in_place precedent and why the scope narrowed to the runaway.
- S4: the Root row changed, plus a paragraph "An obligation never ends on its last `Rc` alone" (:144) with LastRc.
- S7: a "logged value is sealed" bullet (:205) and the field-by-field audit table, including the `NodeFlags.bound` Cell. It is written only under `!value::source::cold()` (interact.rs ~:484, :495, :550).
- S9: the INERT paragraph (:256).
- The "Built so far" section was not updated for r16.

## Mutants (each run, each caught, then restored by Edit)
- **drop_each stops at the first fault** (forget the rest). Caught by:
  - V2 `checks_at_generated_boundaries_change_no_live_step`;
  - V3 `generated_checks_end_as_the_decisions_say`;
  - the two r14 tests;
  - 5 tests in fork_owns_only_its_own.
- **Root::new scope registration does nothing** (`drop(life)` instead of `life.end()`). Caught by `a_root_a_runaway_set_aside_unmounts_with_its_scope`.
- **V unsealed** (`impl ForkValue for Cell<T>`). The ForkValue compile_fail doctests at engine.rs lines 966 and 996 "compiled successfully".

## Still open
- **Run the full checks:**
  - gui lib, plain and with GUI_COLD_CHECK=1;
  - integration tests obligations, process_state, fork_doom, window_owns_work;
  - primitives and shadcn lib;
  - clippy -p gui --all-targets -D warnings;
  - workspace doctests (the new `fork_value!` macro is used in primitives and shadcn).
- **process_state.rs** may flag the new statics: verify.rs HELD; disposal_cost STRINGS/VALUES; fork_owns HELD, POINTED, JOBS, AGAIN, BOMBS16. The integration-test statics are outside its scan of libs, I believe; check.
- **Stale "quarantined" wording that S2 changed** (docs and comments): holder.rs ~:1380–1466, verify.rs ~:454 (the Probe::Teardown doc), fork_doom.rs :438 and :515, and the engine.rs Parts/FreshValue docs that say "a fault would quarantine it".
- **fork_doom.rs** tests at :438/:515 assert a result is quarantined, not dropped. Under the new S2 the result is dropped once the check faults. Expect them to fail; they need updating.
- **The measurement** (above).

## Traps hit across rounds
- **Shell edits on repo files are forbidden** (Edit/Write only); Edit replace_all is the way to rename across a file. Formatting: no whole-file rustfmt on shared files.
- **Other agents edit concurrently.** The clip agent owns focus.rs, turn.rs, app.rs (Pipeline), list/view.rs and mailbox.rs, and changed focus.rs mid-round. Re-read before every edit. Builds break transiently from their work.
- **An Edit fails with "string not found"** when the file changed under you. In r16 the frame.rs S2 edits were found already applied; re-grep first.
- **The `in_check` / `in_cold_frame` / `frame` module is debug-only** (`#[cfg(debug_assertions)]`). Release tests need a release profile with debug-assertions on.
- **A `panic!("literal")` payload is `&str`, not `String`.** Downcast both.
- **A render that writes a scroll offset is a guarded panic,** so you can't use `scroll_to` in a V2 render.
- **Coherence:** a blanket over `T: Copy` conflicts with Rc impls (upstream may add Copy). `Box<T>`/`&'static T` are fundamental and conflict with `impl<T: FreshValue> Parts for T`; they implement FreshValue instead.
- **Private gui types** cannot be named from engine.rs macros. Put `parts_whole!` / `fork_value_audited!` next to the type, and outside doc comments (a macro call inserted inside a `///` block broke row.rs once).
- **HashMap iteration order is random:** make repro tests deterministic. Setup closures are not rerun inside a check.
- **The process_state lint** lists every engine static, so new statics in lib code need ALLOWED/COUNTS entries.
- **Memory pressure:** use CARGO_BUILD_JOBS=4, one cargo at a time; a full gui lib run takes over 10 minutes under load. Other agents' test binaries (`compositor::replay::a_fault_before_any_input...`) fail independently of F1.

