# K8-PORT round 1

## Round 2

Final workspace check: PASS (exit 0). After the claim extension, K8-PORT removed the three unused helpers and their imports from shadcn part.rs. Clippy also identified a redundant clone in the ported callbacks fixture. All ten callback tests passed plain and cold after its removal.

Verification passed plain and with `GUI_COLD_CHECK=1` for components (20), dispatch_turn (16), k4d_r1 (13) and window_owns_work (33). The scoreboard returned zero for `--measure --flows`: all 41 flows passed both ways, and all 57 measures ran with zero regressions. Slice is 0, tests is 3, and GALLERY owns docs-app 3. The workspace check exited 1 solely on shadcn Clippy's dead-code errors for `bind_field`, `part_root` and `part_at` in K8's part.rs. Build, formatting, GUI and primitives Clippy, dependency bans and scoreboard ratchets passed. The changes are uncommitted.

The dispatch test faults a dynamic-view source and checks both the held row and its recovery while a sibling advances. The write-barrier tests fault a `show` predicate at mount and after invalidation, check that the diagnostic names `show`, and read the destination signal to prove the write never landed. A later row's setup effect updates an earlier sibling in one frame. A separate test faults a child row's setup effect and then updates only its bound label, checking the full parent and child output. A dependency-free fault in a `show` source leaves the independent sibling's cold evaluation count at three over three updates.

The inventory audit also moved steady-frame source reads, pure cold evaluation, row setup effects and frozen-row work to control nodes. Zero tests were deleted. Three legacy test sites remain, one per test:

- `components.rs::a_parent_restyles_a_components_root_through_every_render` checks that parent style is reapplied when the same legacy instance replaces its root on rerender. ADR-0027 requires a run-once component to keep a box at its root and places structural ranges inside it. Existing run-once tests cover restyle on that retained box. A trial that returned a boxless dynamic range as the component root observed the row's own width of 40 rather than the parent's 120 and was discarded.
- `components.rs::a_panic_as_props_are_passed_leaves_the_childs_props_in_place` reads the child's prior prop after a failed comparison during legacy prop delivery. A run-once component receives its inputs at setup and has no such prop transaction.
- `dispatch_turn.rs::a_props_comparison_that_panics_leaves_the_child_as_it_was` checks the parent advances while that same legacy prop transaction fails, then observes later delivery without a second setup. Control-source recovery is covered independently in this round.

## D148 disposition

GALLERY owns the three remaining docs-app sites and the gallery page contract. The working wrappers remain in place. The slice has zero legacy sites. The tests family has 20, all in the 14 tests named in `k8-delete-list.md`. K8-PORT removed zero tests.

The counter proposes 23 from the caller's current value of 22. The caller keeps 22, the bound model ends at 11, and the three labels must read 2, 11 and 22. The carousel tab membership handle has the D148 MEMBERS classification. Running the lint then exposed four obsolete exemptions: the navigation menu now stores its panels in a map, and the splitter's handle name is a signal of a function pointer. The four exemptions have been removed.

All 20 component tests and all 18 component lint tests pass plain and cold, including the counter and the carousel audit. The cell-field target also passed both ways. `score.py --measure --flows` exited 0: 41/41 flows passed in each mode, and all 57 measure cases ran with zero regressions.

`tools/check.sh` exited 1. The locked workspace build, dependency bans and scoreboard passed. The run found formatting differences in BIND-VALUE's in-progress files and Clippy rejected `rt.renders_run += 1` in its reactive/runtime.rs. The build also warned about the three unused shadcn helpers reserved for K8. The green workspace check remains outstanding.

## Earlier checkpoints

The earlier checkpoint stopped at the callback-controlled model. The shared checkout at 8a85f69b scores slice 0, docs-app 4, tests 43 and gui-internal 18. This task removed zero tests. Its edits are uncommitted.

## Blocking reproducer

In the counter helper in `crates/gui/tests/components.rs`, replace the legacy component and prop projection with `gui::component::once::component(move || { ... })` and `once::use_model(n)`. Keep the bump watcher and bind the label with `text_bound(move || format!("n {}", n.get().expect("mounted counter")))`. Leave the callers and assertions intact.

Running `cargo test --locked -p gui --test components a_model_is_kept_by_the_component_or_bound_to_the_caller` returned 101. The callback heard 21 and the caller's model advanced to 11. The three labels were 2, 11 and 20. The last label must follow the caller's doubled value to 22. Restoring the original helper made the same test pass.

ADR-0026 specifies a tracked getter for callback-based binds. The current `Bind::value` accepts a value, and run-once setup copies it into the shown signal. The caller needs to retain control over writes and update the display while the counter stays mounted. The guard recorded the contract gap for K8 in `docs/issues.tsv` at line 222.

## Verification

The three command tests, three select tests, 26 shadcn slice tests, 16 dispatch-turn tests and two Chrome colour tests passed plain and with `GUI_COLD_CHECK=1`. The colour test and cell-field audit contained unrelated names counted by the legacy scan. The windowed list and compositor test files already use run-once.

The cell-field audit failed on fields in SessionState, Origins and Diagnostics. Its synthetic detection test passed. The guard recorded the audit failure for the architect. The command migration also exposed three unused helpers in the unclaimed shadcn part.rs file (bind_field, part_root and part_at).

## Continuation on master

The scoreboard now reports slice 0, docs-app 3 and tests 21. Fourteen tests account for 20 legacy sites in `k8-delete-list.md`. The other site is the counter awaiting BIND-VALUE. No tests were removed. The dispatch and presence matrices now exercise the Render gate through a control source. The callback ownership scenarios passed plain and cold.

The docs page section type no longer collides with the scoreboard's styled part matcher. A trial port of the three actual gallery sites failed `cargo test --locked -p shadcn --example docs previews_follow_the_page_without_running_its_render`. The page's arbitrary render closure can read state, change the text of a mounted preview, add a demo and change its playground. Evaluating the closure during setup takes only its initial snapshot. The working wrappers are retained. The architect has the gallery contract issue in the ledger.

The Vega command/select verdict exited 0. CommandDemo scored 87.8 (baseline 87.8), and all three Select demos scored 100 (baselines 98.5, 98.5 and 98.9).

The synthetic component-lint case passed, but `no_signal_holds_a_cell` failed both plain and cold on `primitives:carousel.rs: Signal<Members<(usize, NodeRef)>>: Members.0`. This is separate from issue 222 and is filed with the architect. The three unused helpers in shadcn part.rs remain K8 deletions.

Before the counter integration, the 20 component, five dispatch-kind, nine K4d gate and 33 window ownership tests passed plain and cold. The restored gallery regression also passed both ways. The command/listbox and callback ownership review returned no IMPORTANT findings.

`score.py --measure --flows` exited 0 with 57 measure cases, zero regressions and zero failed measure commands. It counted 39 of 41 flows plain and all 41 cold. A direct rerun of the five plain flow targets passed all 41. The workspace check built all targets and passed dependency bans. It failed on formatting in PLOT-HOVER's plot.rs and dead-code errors for the three K8 helpers.

## D147 and BIND-VALUE integration follow-up

All nine approved D147 plumbing entries are in `cell_fields.rs`. Both tests in the cell-field target pass plain and with `GUI_COLD_CHECK=1`.

The counter now uses `once::use_model`, a bound text label and the caller's doubled-value getter. The test-family score is 20, all covered by the deletion inventory. The counter test itself fails plain and cold. It gets callback argument 23 where the existing assertion requires 21. The bound sibling has already advanced from 10 to 11 when `UseModel::update` invokes the getter, so it increments 22. The failing integration is preserved for BIND-VALUE with its watcher and assertions intact. The gallery's three legacy sites still await a contract decision.

