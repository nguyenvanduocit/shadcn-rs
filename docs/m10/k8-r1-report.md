# K8 round 1

## Round 1 engineer report

D151 makes a root body a mount-time operation. The root mount-panic reproduction initially left the second frame empty. With the retry change, both the empty first frame and the successful second mount pass, plain and cold. The existing descendant-panic test now reads its switch in a dynamic view and keeps its window-retention assertions. D152 builds the chrome frame once. Six decoration tests passed, including toggling chrome around state held by the app.

D153 placement reproduced x = 150 for a child declared at x = 50. The range placement and named restyle-fault tests failed before the expander change and passed afterwards. The keyed-move regression reported in issue 230 passes plain and cold after the fixture makes its ordering signal the keyed list's source. Its focus, identity, geometry and motion assertions remain.

Field reports record the instance names from successful component setups in `FrameReport.setups`. The first field-summary counter counts setups. The final counter records the frame's binding evaluations. Component names still appear in the recent-frame history, and the counts participate in the replay digest. The checked-in resize log now expects frame 2 digest `d51c70d14cec1046`. Two independent live recordings and replay of the cut log agree. The window body and decorated app content have stable diagnostic names across the live and replay entry points. All 26 active field replay tests and six field log tests passed, including ten replays of a real panic and CLI export of the minimized case.

The generated live tree now uses keyed children and bound row data. The independent expected tree is built directly from the generator model and laid out from scratch. The 16 default seeds passed the initial migration.

The port removed `Slot`, shadcn `Part` and `PartProps`, and the legacy props parameter of `UseModel`. The component wrappers and the primitives collection now use bound values. A signature-only edit outside the initial claims was required in `crates/shadcn/src/alert_dialog.rs`.

### Failure classes and independent checks

| Classes | Fixture and observable result |
| --- | --- |
| 1–3, 19. Panic, re-entry, disposal and late delivery | `a_root_body_that_panics_at_mount_retries_next_turn`, `a_child_whose_setup_panics_leaves_its_slot_empty_and_the_rest_drawn`, and the addressed sort-after-splice worker test check the next usable frame and which owner receives work. |
| 4, 5. Order and equality | The keyed structure generator compares actual row order after edits. The collection tests exercise a bound item without `PartialEq` using the node's membership binding. |
| 7–9. Nesting, identity and a fault introduced by a later edit | Absolute placement reads the marker's actual parent and x coordinate. Keyed reordering, opening a branch and inserting a sibling compare the retained identifiers. The virtual row's role-count sequence 1 → 2 → 1 checks semantics, diagnostics and recovery. |
| 10, 13, 15. Hidden nodes, bounded work and freezing | Presence tests retain the exit deadline and suppress user callbacks while leaving. The grouped million-row list records zero extra item-position reads or role checks for a scroll within its mounted window. |
| 11, 12, 16. Independent checking and isolated state | `random_tree_referee_rejects_a_model_snapshotted_at_mount` compares real output with the independently rebuilt model. Layout's `seeded_edits_find_a_root_that_ignores_its_segment` and presence's `the_referee_catches_a_missed_revival_and_a_dropped_exit` exercise intentional faults. The two-window fixture checks that one window's fault leaves the other's cold check running. |
| 18, 26. Mount-time reads and competing update paths | Clicking the bound-reader fixture changes one label, evaluates one binding and runs zero setups. Chrome toggles retain application state. The window script exercises the single keyed list implementation for both workload sizes. |

The migration retains existing tests for repeated setter order (6), lints (14), field incident detection and shutdown (20, 22) and replay selection (24). It introduces no resource admission policy (17), multi-key cap (21), process clock (23) or time-budget scheduler (25).

### Windowed list API and historical comparison

Removed the public `gui::virtual_list` and `virtual_list_in` constructors and ported their engine and test callers to `virtual_each`. The surviving `list::virtual_list` module contains list state and the run-once window implementation. The unrelated primitive methods still use that implementation.

The K4c windowed-list release test executable was built on November 27 at 05:02, before checkpoint `7067ef01`. Its original `the_windowed_list_against_the_list_built_at_render` test was run before recompiling the release test target. Its SHA-256 is `fa01cee5e426f86631548191d092367b5a754a1a76219c3c996f688f1904f41f`. Running its original script 15 times per workload gave the following maximum allocations per frame for the old renderer. The current test prints these fixed observations next to the run-once measurements and still checks the allocation budgets and zero keyed moves.

| Historical renderer | Wheel 5000 | Middle | Wheel 3000 | Wheel −6000 | End | Start | Wheel 100 ×30 | Rest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10,000 rows | 2,645 | 4,747 | 3,976 | 3,434 | 3,689 | 3,492 | 1,059 | 4 |
| 10,000,000 rows | 2,645 | 4,973 | 4,147 | 3,587 | 3,906 | 3,493 | 1,063 | 4 |

On the final K8 build the same script (15 runs) measured 2,181 / 5,930 / 3,579 / 3,064 / 4,670 / 4,385 / 951 allocations per frame at 10,000 rows. At 10 million rows it measured 2,181 / 6,145 / 3,739 / 3,198 / 4,880 / 4,387 / 955. Both workloads had four allocations at rest, stayed below the existing action budget of 7,500 and reported zero keyed moves in every step.

The published layout frame retains one path segment and parent per node. Live layout still uses `NodePath` for reconciliation, held binding values, and restoring identities after relocation. Presence still uses `leaving_copy` and frozen handlers. The deleted exit ghost, takeover/splice and `motion::inert` belonged to the legacy bridge.

### Deleted test inventory

- `a_parent_restyles_a_components_root_through_every_render` tested replacement of a child's output by a tracked render.
- `a_panic_as_props_are_passed_leaves_the_childs_props_in_place` tested the legacy props transaction.
- `a_props_comparison_that_panics_leaves_the_child_as_it_was` tested the same transaction in dispatch.
- `a_parent_renders_before_its_child_and_a_child_it_rendered_is_not_rendered_twice` asserted parent-before-child tracked render callbacks and their counts. A run-once parent and child have no such callbacks. `a_write_from_a_handler_updates_only_the_reader` ports the surviving invalidation contract to a real pointer click, two bound labels, one binding evaluation and zero setups.
- `equal_props_skip_the_child_and_changed_ones_render_it` compares legacy props to schedule a render.
- `a_callback_the_child_kept_in_setup_calls_the_closure_passed_last` tests the removed Ctx::event handle.
- `a_shared_callback_replaced_for_one_child_stays_for_the_other` replaces a callback by passing new legacy props and compares the saved Ctx::event handle.
- `a_decorating_callback_calls_the_one_it_wraps_and_is_freed_with_the_tree` depends on Ctx::event finding a new callback after every tracked render, including the handle's post-disposal default.
- `handles_to_an_optional_and_a_plain_callback_call_their_own_fields` tests Ctx::event_opt and Ctx::event field extraction.
- `a_cold_check_leaves_what_a_held_handle_calls` expects a cold parent render to pass a different callback into the same Ctx::event handle.
- `an_idle_render_waits_for_a_frame_with_time_and_input_never_does` tests the deleted scheduler's render lanes.
- `a_kept_root_whose_key_changed_is_placed_by_its_new_one_without_rendering` changes the key of the same live child description on another tracked parent render.
- `a_cold_check_then_a_live_update_to_the_same_placeholder_passes_its_props` tests passing new legacy props after a fork has already visited the replacement placeholder.

### Issue dispositions and evidence

| Issue | Result |
| --- | --- |
| 40 | D043 already changed `patch_children` to match both in-flow and retained offstage children. The slow path only runs after both lists fail to match. The hidden-child layout and allocation tests exercise this path with up to 1,000 descendants. |
| 45 | Deleted the legacy exit ghost, its motion splice and takeover, and `motion::inert`. The run-once presence ledger keeps its own `leaving_copy` to retain identities, freeze bindings, remove handlers and report exit completion. A nested exit keeps the deadline and owner it already had. The 38 focused presence tests passed plain and cold. |
| 71 | The release Burst 30 action measured 2,638 UI-thread allocations after removing 45 eager context allocations. D156 assigns the regression to TOAST-ALLOC (issues.tsv row 235), with a provisional stress ceiling of 2,678. TOAST-ALLOC owns the per-site comparison and the return to at most 2,150. The coordinator owns the guard disposition. See the allocation profile below. |
| 102 | D153 splices component ranges into an enclosing box. The placement, keyed reorder, opening branch, sibling insertion and named `restyle` checks cover the physical tree. |
| 103 | The sort-after-splice regression passes using addressed worker delivery. |
| 137 | Removed the unused snapshot `focus_ring_on` helper. |
| 155 | The scoreboard finds zero legacy sites in every family, test, example and engine bucket. |
| 163 | Deleted the tracked parent render, props handoff and shared legacy mount that reused a stale theme or design edit closure. |
| 207 | D154 finds the outermost item roles after component and control expansion. One item receives the slot. Multiple items produce a named fault, and the wrapper keeps the slot until the row is repaired. D155 excludes explicit decorative roots. The command fixture exposes 111 options with set size 111 and one-based ranks, excluding its separator and heading. The previous checked-in snapshot already had the right option ranks. The fixture now checks the list’s total directly as well. |
| 218 | Removed stale closure and shared-handle inventory entries. Both inventories now cover the run-once body, bound model getter and current component definitions. All 15 process-state and all three kept-closure tests passed. |
| 230 | The keyed move retains focus, motion, positions and IDs, plain and cold. |
| 233 | Gui, primitives and shadcn all-target Clippy passed with `-D warnings` following the migration. The final workspace gate includes the stress example and the repaired fixtures. |

The scoreboard after D155 and the virtual list API removal returned 0 legacy sites, 41/41 flows in each mode, and 57 measure cases with zero regressions and zero failed commands. All 96 setup, unmount and binding measurements also matched or improved on the corresponding last observations in the tracked HEAD ledger. Collection membership resolves its data, disabled and unavailable flags from the same node binding and storage, including for a non-comparable item. The public roving and listbox APIs required no edit.

K8 changes the tracked `#[test]` count from 3,035 to 3,033 (13 deleted, 11 added). The shared checkout scan counts 3,049, including 16 tests in the parked app. The migrated reader-invalidation test remains in that count. D157 accepts the tracked delta and records the K8 test-count baseline.

`tools/check.sh` passed on the final source changes. It built the workspace with all targets locked and passed formatting, Clippy for gui/primitives/shadcn with `-D warnings`, dependency bans and scoreboard ratchets. The K8 row in `docs/m10/score.tsv` records 41/41 flows in both modes. The changed primitive and shadcn component scenarios passed plain and cold. The final plain GUI unit pass outside compositor replay passed 1,210 tests, with six ignored. Compositor replay ran separately, including the full wheel fault matrix. The cold GUI unit run including compositor replay passed 1,235 tests, with seven ignored. The dispatch callback fault matrix passed plain and cold (431 and 1,095 seconds). The repaired focus, input, accessibility, incident recovery, and retained-rendering integration fixtures passed plain and cold. The field tests now wait for the recorder’s final `.log` publication before reading or removing the session directory. The process-state inventory no longer lists the deleted `Taken` enum. The 5,000-row table action passed at 1,127,974 UI-thread allocations on backspace, against its 1,230,000 budget. The complete compositor wheel fault matrix passed on its isolated rerun (990 seconds).

The eight changed stress workloads (tree, reactive, feed, random, shuffle, dashboard, table and toasts) passed the canonical release-with-debug-assertions cold scripts. The unoptimized debug build overflows the default macOS main stack in the existing 120-level layout workload. The coordinator assigned this to the layout owner before RELEASE (issues.tsv row 236, guard issue 235). The issue contains the reproducer, symbolized crash stack and frame-size comparison. K8 leaves the 120-level workload intact.

### Burst 30 allocation profile for issue 71

| Evidence | UI-thread allocations | All-thread DHAT allocations |
| --- | ---: | ---: |
| K4GREEN recorded acceptance, `docs/m10/runs/K4GREEN/r1-stress-plain-2.output` | 2,122 | — |
| November 30 06:06 release binary, before PORT-overlay | 2,132 | — |
| K8 before lazy component context initialization | 2,683 | 3,125 |
| K8 with lazy component context initialization | 2,638 | 3,080 |

The final ordinary release confirmation ran at 1-minute load 9.04 on 10 CPUs and measured 2,638 against the provisional D156 ceiling of 2,678. The November 30 binary is `target/l2-after/stress`, SHA-256 `aa7f40e120ee956d425856a8da8d4d93a4e9f45a55936498c10d13cef29df13e`. The invocation was `--run toasts --cycles=0 --monkey=0`, with 1-minute load 3.88 on 10 CPUs. No retained stress executable or Burst 30 allocation row was found for `fe79954f` or `3ab3ddb4`. The earlier binary predates the keyed toast announcer introduced at `2e57d0b4`. These observations therefore do not identify the allocation delta at the K8 boundary.

The action-scoped DHAT captures include render-thread and GPU-backend work. The release counter measures the UI thread only. `target/k8-toast-profile.json` and `target/k8-toast-after.json` have SHA-256 hashes `3001bd8c41a2896e7aed19a1985e32d8065f2caf7217395913482d62716f1d5b` and `2a507fe40c33244ddde50ea39f992a214ff5f3d14cf107dd34075c3bfc54c52f`. Changing the eager fallback context in `component::create` to lazy allocation removed 45 allocations and 2,880 bytes. A child with an inherited context now clones the existing Rc. Thirty of these allocations were announcer row setups. D151 root-body cloning, per-setup name strings, member projection and D154/D155 role checks each contributed zero new allocation sites during this action. Setup names are static references and this burst mounts control rows. Splicing includes pre-existing allocations for a control description, reflected semantics, a resolved layer and the dirty list. Their corresponding operations can be read in `3ab3ddb4` at `component.rs:830,2154,2785` and `Attrs::told`.

The table assigns all 3,080 observed allocations to a site using the nearest symbolized repository frame after the allocator. For dependency-only stacks it uses the available dependency frame. A line of zero means DHAT supplied the function without a source line. Counts merge stacks with the same function and line. The tag identifies the code owning that allocation, not the commit that changed how often a caller reached it. For example, the keyed announcer also drives pre-existing reactive, layout and paint code. Component code accounts for 139 direct allocations and engine, dependencies and harness for 2941. The removed eager fallback appears separately.

| Allocation site in the capture | Count | Tag |
| --- | ---: | --- |
| `component::create` eager empty context | 45 → 0 | Engine as before, removed during K8 |
| `gui/src/gpu/frame.rs:3025 submit` | 133 | Engine as before |
| `gui/src/reactive/signal.rs:149 create` | 87 | Engine as before |
| `gui/src/reactive/trace.rs:24 fmt` | 74 | Engine as before |
| `gui/src/text/raster.rs:84 push` | 70 | Engine as before |
| `gui/src/text/mod.rs:1030 break_piece` | 66 | Engine as before |
| `primitives/src/toast.rs:187 read` | 60 | Port-family component |
| `gui/src/paint.rs:1043 blank` | 59 | Engine as before |
| `gui/src/figure.rs:425 subpaths` | 50 | Engine as before |
| `gui/src/layout/patch.rs:1325 resolve_own` | 49 | Engine as before |
| `gui/src/geometry.rs:213 fmt` | 49 | Engine as before |
| `gui/src/geometry.rs:392 child` | 48 | Engine as before |
| `gui/src/layout/patch.rs:159 build` | 48 | Engine as before |
| `gui/src/layout/mod.rs:361 new` | 48 | Engine as before |
| `gui/src/paint.rs:2157 chunk` | 48 | Engine as before |
| `gui/src/svg.rs:57 parse` | 45 | Engine as before |
| `gui/src/reactive/runtime.rs:911 adopt` | 45 | Engine as before |
| `gui/src/gpu/atlas.rs:186 upload` | 44 | Engine as before |
| `gui/src/element.rs:1186 into_element` | 42 | Engine as before |
| `gui/src/gpu/atlas.rs:213 page_view` | 34 | Engine as before |
| `gui/src/reactive/effect.rs:152 {closure#0}` | 34 | Engine as before |
| `gui/src/text/mod.rs:1000 shape` | 32 | Engine as before |
| `gui/src/element.rs:336 told` | 31 | Engine as before |
| `gui/src/value.rs:92 setting` | 30 | Engine as before |
| `shadcn/src/sonner.rs:162 show_options` | 30 | Port-family component |
| `gui/src/layout/binding.rs:527 bind` | 30 | Engine as before |
| `primitives/src/toast.rs:164 text` | 30 | Port-family component |
| `gui/src/clock.rs:572 {closure#0}` | 30 | Engine as before |
| `gui/src/reactive/signal.rs:251 {closure#0}` | 30 | Engine as before |
| `gui/src/layout/engine/grid.rs fallback_layout` | 29 | Engine as before |
| `gui/src/gpu/mod.rs:2000 texture` | 27 | Engine as before |
| `gui/src/gpu/frame.rs:2782 submit` | 24 | Engine as before |
| `gui/src/gpu/chunks.rs encode_items` | 23 | Engine as before |
| `gui/src/gpu/record.rs:212 push` | 23 | Engine as before |
| `gui/src/layout/engine/cache.rs:912 store` | 18 | Engine as before |
| `gui/src/component/children.rs:46 insert` | 18 | Engine as before |
| `gui/src/component/children.rs:47 insert` | 17 | Engine as before |
| `gui/src/text/raster.rs:151 embolden` | 17 | Engine as before |
| `gui/src/layout/binding.rs:635 resolve_mark` | 16 | Engine as before |
| `gui/src/gpu/path.rs:157 records` | 16 | Engine as before |
| `gui/src/text/mod.rs:778 pieces` | 15 | Engine as before |
| `gui/src/figure.rs:534 move_to` | 15 | Engine as before |
| `gui/src/reactive/trace.rs:23 fmt` | 15 | Engine as before |
| `gui/src/gpu/chunks.rs:114 rect` | 13 | Engine as before |
| `gui/src/value.rs:1040 bound` | 13 | Engine as before |
| `gui/src/layout/patch.rs:1699 patch_children` | 12 | Engine as before |
| `gui/src/component.rs:2240 {closure#6}` | 12 | Engine as before |
| `gui/src/styled.rs:44 motion` | 12 | Engine as before |
| `gui/src/element.rs:2226 child` | 12 | Engine as before |
| `gui/src/text/mod.rs:1054 break_piece` | 12 | Engine as before |
| `gui/src/gpu/chunks.rs:564 {closure#9}` | 12 | Engine as before |
| `gui/src/gpu/path.rs:1007 flush` | 11 | Engine as before |
| `src/command/render.rs:1500 {closure#0}` | 11 | Engine as before |
| `gui/src/text/fonts.rs:459 {closure#0}` | 11 | Engine as before |
| `src/command/bind.rs:394 assign_group` | 11 | Engine as before |
| `gui/src/layout/patch.rs:1805 {closure#1}` | 10 | Engine as before |
| `gui/src/gpu/mod.rs:1973 texture` | 10 | Engine as before |
| `gui/src/gpu/mod.rs:2073 push_op` | 10 | Engine as before |
| `gui/src/text/raster.rs:330 move_to` | 10 | Engine as before |
| `gui/src/clip.rs:741 build` | 10 | Engine as before |
| `gui/src/value.rs:1038 bound` | 10 | Engine as before |
| `gui/src/figure.rs:533 move_to` | 10 | Engine as before |
| `gui/src/gpu/chunks.rs:265 encode` | 10 | Engine as before |
| `gui/src/text/raster.rs:419 new` | 10 | Engine as before |
| `gui/src/gpu/frame.rs:889 plan` | 10 | Engine as before |
| `gui/src/layout/binding.rs:696 get` | 10 | Engine as before |
| `gui/src/text/raster.rs:493 coverage` | 10 | Engine as before |
| `gui/src/layout/engine/stack.rs:1406 take` | 9 | Engine as before |
| `gui/src/layout/engine/stack.rs:1178 fill` | 9 | Engine as before |
| `gui/src/figure.rs:433 subpaths` | 9 | Engine as before |
| `gui/src/compositor/compose.rs:38 {closure#0}` | 9 | Engine as before |
| `gui/src/geometry.rs:372 default` | 9 | Engine as before |
| `gui/src/text/mod.rs:1645 metrics` | 9 | Engine as before |
| `gui/src/layout/engine/stack.rs:835 preliminary` | 9 | Engine as before |
| `gui/src/gpu/frame.rs:2844 {closure#15}` | 9 | Engine as before |
| `gui/src/layout/place.rs:105 place` | 8 | Engine as before |
| `gui/src/gpu/frame.rs:2137 entry_ops` | 8 | Engine as before |
| `gui/src/gpu/mod.rs:1999 texture` | 8 | Engine as before |
| `gui/src/layout/engine/stack.rs:861 preliminary` | 8 | Engine as before |
| `gui/src/gpu/frame.rs:2798 submit` | 8 | Engine as before |
| `gui/src/figure.rs:627 build` | 8 | Engine as before |
| `gui/src/gpu/frame.rs:2795 submit` | 8 | Engine as before |
| `gui/src/gpu/record.rs:375 push` | 8 | Engine as before |
| `gui/src/layout/engine/stack.rs:1426 put` | 8 | Engine as before |
| `gui/src/gpu/frame.rs:2796 submit` | 8 | Engine as before |
| `shadcn/examples/stress/scenes.rs:1331 {closure#0}` | 8 | Engine as before |
| `shadcn/examples/stress/scenes.rs:1330 {closure#0}` | 8 | Engine as before |
| `gui/src/component/control.rs:997 order` | 7 | Engine as before |
| `gui/src/element.rs:1144 with_kids` | 7 | Engine as before |
| `gui/src/component/control.rs:1546 resolve_control` | 7 | Engine as before |
| `gui/src/gpu/words.rs:338 upload` | 7 | Engine as before |
| `gui/src/layout/engine/flex.rs:756 generate_anonymous_flex_items` | 7 | Engine as before |
| `gui/src/inspect.rs bytes` | 7 | Engine as before |
| `shadcn/examples/stress/scenes.rs:1329 {closure#0}` | 7 | Engine as before |
| `src/track/metadata.rs:33 set_size` | 7 | Engine as before |
| `gui/src/layout/engine/flex.rs collect_flex_lines` | 7 | Engine as before |
| `gui/src/gpu/arena.rs:178 write` | 7 | Engine as before |
| `gui/src/gpu/path.rs:575 curve_set` | 7 | Engine as before |
| `gui/src/clip.rs:1021 pack` | 7 | Engine as before |
| `gui/src/gpu/path.rs:104 records` | 7 | Engine as before |
| `gui/src/gpu/path.rs:931 upload` | 7 | Engine as before |
| `gui/src/element.rs:160 in_owner` | 7 | Engine as before |
| `shadcn/examples/stress/scenes.rs:1332 {closure#0}` | 7 | Engine as before |
| `gui/src/component/control.rs:1533 resolve_control` | 7 | Engine as before |
| `gui/src/text/mod.rs:3923 break_fit` | 6 | Engine as before |
| `gui/src/component/control.rs:1201 occurrences` | 6 | Engine as before |
| `gui/src/component/control.rs:766 read` | 6 | Engine as before |
| `gui/src/component/control.rs:518 merge` | 6 | Engine as before |
| `gui/src/component/children.rs:86 reorder` | 6 | Engine as before |
| `gui/src/component/control.rs:1263 longest_increasing` | 6 | Engine as before |
| `gui/src/component/control.rs:884 commit` | 6 | Engine as before |
| `gui/src/gpu/words.rs:148 write` | 6 | Engine as before |
| `gui/src/component/control.rs:810 commit` | 6 | Engine as before |
| `gui/src/component/control.rs:1259 longest_increasing` | 6 | Engine as before |
| `gui/src/component/control.rs:1214 occurrences` | 6 | Engine as before |
| `gui/src/clip.rs:1004 pack` | 6 | Engine as before |
| `gui/src/inspect.rs:760 clone` | 6 | Engine as before |
| `gui/src/svg.rs:164 path_data` | 6 | Engine as before |
| `gui/src/component/control.rs:807 commit` | 6 | Engine as before |
| `gui/src/clip.rs:1006 pack` | 6 | Engine as before |
| `gui/src/devtools.rs:2031 run` | 6 | Engine as before |
| `gui/src/component/children.rs:82 reorder` | 6 | Engine as before |
| `gui/src/gpu/frame.rs:799 plan` | 6 | Engine as before |
| `gui/src/text/mod.rs:1031 break_piece` | 6 | Engine as before |
| `gui/src/text/mod.rs:3944 break_line` | 6 | Engine as before |
| `gui/src/gpu/frame.rs:771 plan` | 6 | Engine as before |
| `gui/src/gpu/frame.rs:768 plan` | 6 | Engine as before |
| `gui/src/element.rs:1319 attr` | 6 | Engine as before |
| `gui/src/compositor/mod.rs:470 of` | 5 | Engine as before |
| `gui/src/component/control.rs:280 node` | 5 | Engine as before |
| `gui/src/inspect.rs:235 {closure#4}` | 5 | Engine as before |
| `gui/src/engine.rs:2167 take` | 5 | Engine as before |
| `gui/src/interact.rs:1462 refresh` | 5 | Engine as before |
| `gui/src/engine.rs:550 {closure#0}` | 5 | Engine as before |
| `gui/src/layout/engine/mod.rs:1233 settle` | 5 | Engine as before |
| `gui/src/component/control.rs:160 each` | 5 | Engine as before |
| `gui/src/clip.rs:1023 pack` | 5 | Engine as before |
| `gui/src/scene.rs:198 default` | 5 | Engine as before |
| `gui/src/reactive/runtime.rs:1918 record_write` | 5 | Engine as before |
| `gui/src/component/control.rs:161 each` | 5 | Engine as before |
| `gui/src/paint.rs:1788 tables` | 5 | Engine as before |
| `gui/src/paint.rs:1785 tables` | 5 | Engine as before |
| `gui/src/reactive/mod.rs:209 new` | 5 | Engine as before |
| `gui/src/component/control.rs:159 each` | 5 | Engine as before |
| `gui/src/gpu/frame.rs:880 plan` | 5 | Engine as before |
| `gui/src/gpu/path.rs:1143 push` | 5 | Engine as before |
| `gui/src/component.rs:516 into_element` | 5 | Engine as before |
| `gui/src/component/control.rs:358 fresh` | 5 | Engine as before |
| `gui/src/layout/engine/mod.rs:1669 relayout` | 5 | Engine as before |
| `gui/src/layout/engine/mod.rs:1670 relayout` | 5 | Engine as before |
| `gui/src/figure.rs:447 subpaths` | 5 | Engine as before |
| `gui/src/inspect.rs:1000 join` | 4 | Engine as before |
| `gui/src/paint.rs:535 id` | 4 | Engine as before |
| `gui/src/gpu/frame.rs:2755 submit` | 4 | Engine as before |
| `gui/src/compositor/mod.rs:536 changed` | 4 | Engine as before |
| `src/track/buffer.rs:791 barrier` | 4 | Engine as before |
| `gui/src/inspect.rs:1006 ms` | 4 | Engine as before |
| `gui/src/gpu/words.rs:195 upload` | 4 | Engine as before |
| `gui/src/clip.rs:1157 build` | 4 | Engine as before |
| `bit-vec-0.9.1/src/lib.rs:1616 grow` | 4 | Engine as before |
| `gui/src/scene.rs:197 default` | 4 | Engine as before |
| `gui/src/clock.rs:566 {closure#0}` | 4 | Engine as before |
| `gui/src/layout/mod.rs:1303 alloc` | 4 | Engine as before |
| `gui/src/gpu/path.rs:1184 merged` | 4 | Engine as before |
| `gui/src/layout/patch.rs:168 build` | 4 | Engine as before |
| `gui/src/scene.rs:196 default` | 4 | Engine as before |
| `gui/src/paint.rs:1772 tables` | 4 | Engine as before |
| `gui/src/gpu/frame.rs:2922 submit` | 4 | Engine as before |
| `gui/src/gpu/clips.rs:705 relink` | 4 | Engine as before |
| `gui/src/gpu/frame.rs:2714 {closure#0}` | 4 | Engine as before |
| `gui/src/paint.rs:2120 chunk` | 4 | Engine as before |
| `primitives/src/toast.rs:507 {closure#2}` | 4 | Port-family component |
| `gui/src/layout/patch.rs:167 build` | 4 | Engine as before |
| `gui/src/gpu/path.rs:612 slot` | 4 | Engine as before |
| `gui/src/gpu/path.rs:611 slot` | 4 | Engine as before |
| `gui/src/interact/shown.rs:81 fill` | 4 | Engine as before |
| `primitives/src/toast.rs:682 {closure#1}` | 4 | Port-family component |
| `gui/src/layout/engine/block.rs:911 generate_item_list` | 4 | Engine as before |
| `gui/src/geometry.rs:277 mint` | 4 | Engine as before |
| `gui/src/paint.rs:1230 record_all` | 4 | Engine as before |
| `gui/src/paint.rs:2230 chunk` | 4 | Engine as before |
| `gui/src/component/children.rs:13 clone` | 3 | Engine as before |
| `gui/src/text/mod.rs:3772 rows` | 3 | Engine as before |
| `gui/src/layout/engine/overflow.rs:174 positioned_edge` | 3 | Engine as before |
| `gui/src/compositor/mod.rs:569 put` | 3 | Engine as before |
| `gui/src/gpu/frame.rs:2731 {closure#0}` | 3 | Engine as before |
| `shadcn/src/sonner.rs:396 {closure#0}` | 3 | Port-family component |
| `gui/src/component.rs:1101 insert` | 3 | Engine as before |
| `gui/src/gpu/path.rs:1010 flush` | 3 | Engine as before |
| `gui/src/svg.rs:112 parse` | 3 | Engine as before |
| `gui/src/layout/patch.rs:1174 {closure#19}` | 3 | Engine as before |
| `src/track/texture.rs:192 set_size` | 3 | Engine as before |
| `gui/src/reactive/runtime.rs:1908 record_read` | 3 | Engine as before |
| `gui/src/reactive/trace.rs:33 clone` | 3 | Engine as before |
| `gui/src/devtools.rs:541 execute_one` | 3 | Engine as before |
| `gui/src/reactive/trace.rs:35 clone` | 3 | Engine as before |
| `gui/src/layout/attrs.rs:199 resolve` | 3 | Engine as before |
| `gui/src/value/source.rs:209 join_list` | 3 | Engine as before |
| `gui/src/interact.rs:1124 mark` | 3 | Engine as before |
| `gui/src/gpu/mod.rs:2022 floats_to_bytes` | 3 | Engine as before |
| `gui/src/inspect.rs:108 clone` | 3 | Engine as before |
| `shadcn/src/sonner.rs:572 {closure#0}` | 3 | Port-family component |
| `gui/src/layout/attrs.rs:60 mount` | 3 | Engine as before |
| `gui/src/motion.rs:333 enter` | 3 | Engine as before |
| `gui/src/text/mod.rs:2897 take_drawn` | 3 | Engine as before |
| `gui/src/styled.rs:264 {closure#0}` | 3 | Engine as before |
| `gui/src/element.rs:279 clone` | 3 | Engine as before |
| `gui/src/element.rs:1192 into_element` | 3 | Engine as before |
| `gui/src/component/children.rs:14 clone` | 3 | Engine as before |
| `gui/src/inspect.rs:782 clone` | 3 | Engine as before |
| `shadcn/src/sonner.rs:501 {closure#0}` | 3 | Port-family component |
| `gui/src/layout/patch.rs:1145 {closure#14}` | 3 | Engine as before |
| `gui/src/text/mod.rs:1649 metrics` | 3 | Engine as before |
| `gui/src/gpu/mod.rs:1642 icon` | 3 | Engine as before |
| `gui/src/compositor/mod.rs:1747 apply` | 3 | Engine as before |
| `gui/src/element.rs:1198 into_element` | 3 | Engine as before |
| `gui/src/element.rs:2397 text_bound` | 3 | Engine as before |
| `gui/src/text/mod.rs:1028 break_piece` | 3 | Engine as before |
| `gui/src/text/mod.rs:677 properties` | 3 | Engine as before |
| `gui/src/reactive/runtime.rs:2613 track_render` | 3 | Engine as before |
| `gui/src/component/children.rs:20 with_capacity` | 3 | Engine as before |
| `gui/src/inspect.rs:482 fmt` | 3 | Engine as before |
| `gui/src/gpu/path.rs:945 upload` | 3 | Engine as before |
| `gui/src/gpu/clips.rs:910 depth` | 3 | Engine as before |
| `gui/src/layout/patch.rs:933 {closure#3}` | 3 | Engine as before |
| `gui/src/text/mod.rs:655 family` | 3 | Engine as before |
| `gui/src/motion.rs:348 exit` | 3 | Engine as before |
| `gui/src/gpu/path.rs:943 upload` | 3 | Engine as before |
| `gui/src/devtools.rs:431 {closure#0}` | 3 | Engine as before |
| `gui/src/gpu/mod.rs:2050 icon_parts` | 3 | Engine as before |
| `gui/src/styled.rs:267 {closure#0}` | 3 | Engine as before |
| `gui/src/value.rs:1054 restyle` | 3 | Engine as before |
| `gui/src/gpu/path.rs:849 bin` | 3 | Engine as before |
| `gui/src/gpu/chunks.rs:150 prepare` | 3 | Engine as before |
| `gui/src/gpu/path.rs:1054 encode` | 3 | Engine as before |
| `gui/src/text/mod.rs:685 properties` | 3 | Engine as before |
| `gui/src/gpu/frame.rs:3022 submit` | 3 | Engine as before |
| `gui/src/element.rs:1097 restyle` | 3 | Engine as before |
| `gui/src/component/children.rs:21 with_capacity` | 3 | Engine as before |
| `gui/src/focus.rs:1067 {closure#1}` | 3 | Engine as before |
| `gui/src/gpu/clips.rs:836 diff` | 3 | Engine as before |
| `gui/src/layout/patch.rs:1186 resolve_own` | 3 | Engine as before |
| `gui/src/value.rs:144 into_value` | 3 | Engine as before |
| `gui/src/text/mod.rs:1098 break_piece` | 3 | Engine as before |
| `gui/src/paint.rs:1718 tables` | 3 | Engine as before |
| `gui/src/layout/engine/mod.rs:858 remember_candidates` | 3 | Engine as before |
| `gui/src/value/source.rs:197 join_list` | 3 | Engine as before |
| `gui/src/paint.rs:1239 record_all` | 3 | Engine as before |
| `gui/src/devtools.rs:1074 {closure#0}` | 3 | Engine as before |
| `gui/src/gpu/chunks.rs:596 {closure#10}` | 3 | Engine as before |
| `gui/src/text/mod.rs:868 piece_as` | 3 | Engine as before |
| `gui/src/layout/engine/mod.rs:2043 run` | 2 | Engine as before |
| `gui/src/layout/frame.rs:683 path_of` | 2 | Engine as before |
| `gui/src/app.rs:860 route` | 2 | Engine as before |
| `gui/src/clip.rs:862 place` | 2 | Engine as before |
| `gui/src/gpu/frame.rs:2211 layer_op` | 2 | Engine as before |
| `gui/src/inspect.rs:190 fmt` | 2 | Engine as before |
| `gui/src/clip.rs:781 spaces_at` | 2 | Engine as before |
| `gui/src/scene.rs:189 clone` | 2 | Engine as before |
| `gui/src/clip.rs:896 pack` | 2 | Engine as before |
| `gui/src/clip.rs:747 build` | 2 | Engine as before |
| `src/metal/mod.rs:1189 assign_from` | 2 | Engine as before |
| `gui/src/clip.rs:715 {closure#0}` | 2 | Engine as before |
| `gui/src/clip.rs:737 {closure#1}` | 2 | Engine as before |
| `gui/src/gpu/path.rs:866 bin` | 2 | Engine as before |
| `src/track/buffer.rs:317 set_size` | 2 | Engine as before |
| `gui/src/clip.rs:868 place` | 2 | Engine as before |
| `gui/src/chunk/timing.rs:210 after_submit` | 2 | Engine as before |
| `gui/src/interact.rs:756 of` | 2 | Engine as before |
| `gui/src/scene.rs:188 clone` | 2 | Engine as before |
| `gui/src/layer.rs:433 read_all` | 2 | Engine as before |
| `gui/src/gpu/frame.rs:865 plan` | 2 | Engine as before |
| `src/track/buffer.rs:318 set_size` | 2 | Engine as before |
| `gui/src/clip.rs:1105 visit` | 2 | Engine as before |
| `gui/src/clip.rs:724 build` | 2 | Engine as before |
| `gui/src/devtools.rs:1054 texts` | 2 | Engine as before |
| `gui/src/geometry.rs:441 fmt` | 2 | Engine as before |
| `gui/src/devtools.rs:1080 handled` | 2 | Engine as before |
| `gui/src/gpu/words.rs:176 upload` | 2 | Engine as before |
| `gui/src/gpu/chunks.rs:297 encode` | 2 | Engine as before |
| `gui/src/clip.rs:736 build` | 2 | Engine as before |
| `gui/src/gpu/frame.rs:186 words` | 2 | Engine as before |
| `gui/src/clip.rs:1057 refit` | 2 | Engine as before |
| `gui/src/inspect.rs fmt` | 2 | Engine as before |
| `gui/src/gpu/path.rs:1034 encode` | 2 | Engine as before |
| `gui/src/gpu/frame.rs:2961 submit` | 2 | Engine as before |
| `gui/src/inspect.rs:837 fmt` | 2 | Engine as before |
| `gui/src/interact.rs:1955 set_paths` | 2 | Engine as before |
| `gui/src/layout/frame.rs:681 path_of` | 2 | Engine as before |
| `gui/src/gpu/path.rs:1035 encode` | 2 | Engine as before |
| `gui/src/clip.rs:1045 refit` | 2 | Engine as before |
| `gui/src/scene.rs:190 clone` | 2 | Engine as before |
| `gui/src/gpu/frame.rs:2161 layer_op` | 2 | Engine as before |
| `gui/src/gpu/path.rs:696 draw` | 2 | Engine as before |
| `gui/src/gpu/path.rs:767 draw` | 2 | Engine as before |
| `gui/src/gpu/frame.rs:869 plan` | 2 | Engine as before |
| `gui/src/gpu/words.rs:116 release_span` | 2 | Engine as before |
| `gui/src/clip.rs:852 place` | 2 | Engine as before |
| `gui/src/devtools.rs:996 point_of` | 2 | Engine as before |
| `gui/src/compositor/compose.rs:287 totals` | 2 | Engine as before |
| `gui/src/motion.rs:1100 sample` | 2 | Engine as before |
| `src/track/texture.rs:492 {closure#0}` | 2 | Engine as before |
| `gui/src/figure.rs:442 subpaths` | 2 | Engine as before |
| `gui/src/layer.rs:442 read_layers` | 2 | Engine as before |
| `gui/src/devtools.rs:974 point_of` | 2 | Engine as before |
| `gui/src/clip.rs:891 pack` | 2 | Engine as before |
| `gui/src/interact.rs:2620 click_at` | 2 | Engine as before |
| `gui/src/gpu/frame.rs:2140 entry_ops` | 2 | Engine as before |
| `gui/src/gpu/frame.rs:308 write_whole` | 2 | Engine as before |
| `gui/src/gpu/record.rs:178 push` | 2 | Engine as before |
| `gui/src/layout/mod.rs:119 of` | 2 | Engine as before |
| `gui/src/reactive/runtime.rs:1270 alloc_link` | 2 | Engine as before |
| `gui/src/compositor/mod.rs:1745 apply` | 2 | Engine as before |
| `gui/src/gpu/path.rs:1033 encode` | 2 | Engine as before |
| `gui/src/compositor/mod.rs:693 between` | 2 | Engine as before |
| `gui/src/gpu/mod.rs:1663 icon` | 2 | Engine as before |
| `gui/src/reactive/runtime.rs:879 alloc_slot` | 2 | Engine as before |
| `gui/src/gpu/path.rs:593 curve_set` | 2 | Engine as before |
| `gui/src/gpu/frame.rs:2960 submit` | 2 | Engine as before |
| `sync/mpmc/list.rs:73 new` | 1 | Engine as before |
| `gui/src/compositor/mod.rs:704 between` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:1325 publish_layers` | 1 | Engine as before |
| `gui/src/paint.rs:586 subtree_ends` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:302 write_whole` | 1 | Engine as before |
| `gui/src/gpu/mod.rs:1677 icon` | 1 | Engine as before |
| `gui/src/component.rs:2287 {closure#12}` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:776 plan` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:3007 submit` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:3142 refresh_bind_groups` | 1 | Engine as before |
| `gui/src/app.rs:1272 layout_diff` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:1746 render_scene` | 1 | Engine as before |
| `gui/src/component/control.rs:195 {closure#0}` | 1 | Engine as before |
| `gui/src/layout/engine/row.rs:679 generate` | 1 | Engine as before |
| `gui/src/clip.rs:1035 pack` | 1 | Engine as before |
| `gui/src/component/children.rs:64 compact` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:1693 render_scene` | 1 | Engine as before |
| `gui/src/gpu/path.rs:1167 stage_slots` | 1 | Engine as before |
| `gui/src/gpu/clips.rs:652 rebuild` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:911 plan` | 1 | Engine as before |
| `gui/src/gpu/mod.rs:1608 glyph` | 1 | Engine as before |
| `gui/src/gpu/mod.rs:1771 draw_and_wait` | 1 | Engine as before |
| `gui/src/inspect.rs:388 logged` | 1 | Engine as before |
| `gui/src/compositor/mod.rs:824 default` | 1 | Engine as before |
| `gui/src/text/mod.rs:2910 pin_drawn` | 1 | Engine as before |
| `gui/src/compositor/mod.rs:692 between` | 1 | Engine as before |
| `gui/src/layout/write.rs:568 {closure#4}` | 1 | Engine as before |
| `gui/src/paint.rs:1679 tables` | 1 | Engine as before |
| `gui/src/compositor/compose.rs:32 of` | 1 | Engine as before |
| `gui/src/chunk/timing.rs:248 read` | 1 | Engine as before |
| `gui/src/gpu/words.rs:184 upload` | 1 | Engine as before |
| `gui/src/gpu/clips.rs:663 rebuild` | 1 | Engine as before |
| `gui/src/focus.rs:1068 {closure#1}` | 1 | Engine as before |
| `gui/src/component.rs:2492 marked` | 1 | Engine as before |
| `gui/src/layout/engine/grid.rs:605 accept` | 1 | Engine as before |
| `gui/src/gpu/clips.rs:832 diff` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:303 write_whole` | 1 | Engine as before |
| `src/metal/command.rs:358 update_bind_group_state` | 1 | Engine as before |
| `gui/src/inspect.rs:953 lines` | 1 | Engine as before |
| `gui/src/devtools.rs:232 push` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:939 plan` | 1 | Engine as before |
| `gui/src/inspect.rs:957 lines` | 1 | Engine as before |
| `gui/src/paint.rs:1171 record_all` | 1 | Engine as before |
| `gui/src/compositor/compose.rs:34 of` | 1 | Engine as before |
| `gui/src/gpu/clips.rs:721 decide` | 1 | Engine as before |
| `gui/src/layout/write.rs:607 {closure#4}` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:1721 render_scene` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:3070 refresh_bind_groups` | 1 | Engine as before |
| `gui/src/layout/patch.rs:495 declare` | 1 | Engine as before |
| `gui/src/compositor/compose.rs:33 of` | 1 | Engine as before |
| `gui/src/app.rs:2569 render_for` | 1 | Engine as before |
| `shadcn/examples/stress/main.rs:209 run_scene` | 1 | Engine as before |
| `gui/src/clip.rs:1036 pack` | 1 | Engine as before |
| `gui/src/layout/changes.rs:122 keep_unread` | 1 | Engine as before |
| `gui/src/inspect.rs:192 fmt` | 1 | Engine as before |
| `gui/src/interact.rs:1114 take` | 1 | Engine as before |
| `gui/src/compositor/mod.rs:327 default` | 1 | Engine as before |
| `gui/src/reactive/runtime.rs:808 alloc` | 1 | Engine as before |
| `primitives/src/toast.rs:128 clone` | 1 | Port-family component |
| `gui/src/compositor/compose.rs:31 of` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:2235 transient_slot` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:1316 publish_layers` | 1 | Engine as before |
| `gui/src/layout/mod.rs:1474 take_extra` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:2192 layer_op` | 1 | Engine as before |
| `gui/src/compositor/mod.rs:325 default` | 1 | Engine as before |
| `gui/src/gpu/clips.rs:651 rebuild` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:823 plan` | 1 | Engine as before |
| `src/command/query.rs:63 record_query_write` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:847 plan` | 1 | Engine as before |
| `gui/src/compositor/mod.rs:1748 apply` | 1 | Engine as before |
| `gui/src/element.rs:589 clone` | 1 | Engine as before |
| `gui/src/gpu/clips.rs:829 diff` | 1 | Engine as before |
| `gui/src/layout/engine/mod.rs:2048 run` | 1 | Engine as before |
| `gui/src/compositor/compose.rs:297 totals` | 1 | Engine as before |
| `gui/src/paint.rs:1845 keep_compositing` | 1 | Engine as before |
| `gui/src/compositor/mod.rs:328 default` | 1 | Engine as before |
| `gui/src/interact.rs:2048 pointer_moved` | 1 | Engine as before |
| `gui/src/element.rs:452 convert` | 1 | Engine as before |
| `gui/src/compositor/compose.rs:570 compose_into_shown` | 1 | Engine as before |
| `gui/src/devtools.rs:405 split` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:2227 transient_record` | 1 | Engine as before |
| `gui/src/layout/patch.rs:143 renew` | 1 | Engine as before |
| `gui/src/layout/changes.rs:105 trim` | 1 | Engine as before |
| `gui/src/gpu/mod.rs:582 give` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:929 plan` | 1 | Engine as before |
| `gui/src/layout/changes.rs:189 unread` | 1 | Engine as before |
| `gui/src/clip.rs:1034 pack` | 1 | Engine as before |
| `gui/src/layout/engine/mod.rs:2462 add_hoisted_children` | 1 | Engine as before |
| `gui/src/chunk/timing.rs:205 after_submit` | 1 | Engine as before |
| `gui/src/devtools.rs:399 split` | 1 | Engine as before |
| `gui/src/layout/patch.rs:334 patch` | 1 | Engine as before |
| `src/model/font.rs:1788 scalars_with` | 1 | Engine as before |
| `gui/src/text/mod.rs:876 piece_as` | 1 | Engine as before |
| `gui/src/paint.rs:1165 record_all` | 1 | Engine as before |
| `shadcn/src/sonner.rs:398 {closure#0}` | 1 | Port-family component |
| `gui/src/reactive/runtime.rs:1295 free_link` | 1 | Engine as before |
| `gui/src/compositor/mod.rs:326 default` | 1 | Engine as before |
| `gui/src/app.rs:1235 draw_frame` | 1 | Engine as before |
| `gui/src/inspect.rs:864 fmt` | 1 | Engine as before |
| `src/command/memory_init.rs:68 register_init_action` | 1 | Engine as before |
| `gui/src/gpu/path.rs:1249 words_bytes` | 1 | Engine as before |
| `gui/src/inspect.rs:115 clone_from` | 1 | Engine as before |
| `src/track/texture.rs:1328 barrier` | 1 | Engine as before |
| `gui/src/layout/patch.rs:647 match_layers` | 1 | Engine as before |
| `gui/src/paint.rs:1683 tables` | 1 | Engine as before |
| `gui/src/reactive/runtime.rs:2150 {closure#3}` | 1 | Engine as before |
| `gui/src/paint.rs:1167 record_all` | 1 | Engine as before |
| `gui/src/interact.rs:2440 {closure#0}` | 1 | Engine as before |
| `gui/src/gpu/atlas.rs:255 take` | 1 | Engine as before |
| `gui/src/layout/engine/mod.rs:2519 set_detailed_grid_info` | 1 | Engine as before |
| `gui/src/focus.rs:1773 settle` | 1 | Engine as before |
| `gui/src/clip.rs:1029 pack` | 1 | Engine as before |
| `gui/src/gpu/clips.rs:826 diff` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:791 plan` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:301 write_whole` | 1 | Engine as before |
| `gui/src/reactive/runtime.rs:2482 {closure#0}` | 1 | Engine as before |
| `gui/src/interact.rs:512 {closure#0}` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:765 plan` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:1602 damage` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:2228 transient_record` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:910 plan` | 1 | Engine as before |
| `gui/src/gpu/clips.rs:653 rebuild` | 1 | Engine as before |
| `gui/src/gpu/path.rs:1153 push` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:822 plan` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:3111 refresh_bind_groups` | 1 | Engine as before |
| `gui/src/layout/mod.rs:1194 find_focus` | 1 | Engine as before |
| `gui/src/reactive/runtime.rs:1485 propagate` | 1 | Engine as before |
| `gui/src/component.rs:1650 {closure#0}` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:766 plan` | 1 | Engine as before |
| `gui/src/interact.rs:2417 mouse_down` | 1 | Engine as before |
| `gui/src/compositor/mod.rs:324 default` | 1 | Engine as before |
| `gui/src/paint.rs:1163 record_all` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:3177 refresh_bind_groups` | 1 | Engine as before |
| `gui/src/compositor/mod.rs:1743 apply` | 1 | Engine as before |
| `gui/src/element.rs:1228 into_element` | 1 | Engine as before |
| `gui/src/clip.rs:716 {closure#0}` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:926 plan` | 1 | Engine as before |
| `gui/src/paint.rs:1676 tables` | 1 | Engine as before |
| `gui/src/inspect.rs:253 diff` | 1 | Engine as before |
| `gui/src/paint.rs:1842 keep_compositing` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:2200 layer_op` | 1 | Engine as before |
| `gui/src/devtools.rs:404 split` | 1 | Engine as before |
| `gui/src/element.rs:2059 layer` | 1 | Engine as before |
| `gui/src/compositor/compose.rs:633 compose_into_shown` | 1 | Engine as before |
| `gui/src/compositor/mod.rs:329 default` | 1 | Engine as before |
| `gui/src/gpu/path.rs:1071 encode` | 1 | Engine as before |
| `gui/src/element.rs:312 clone` | 1 | Engine as before |
| `shadcn/examples/stress/main.rs:200 run_scene` | 1 | Engine as before |
| `gui/src/gpu/frame.rs:2159 layer_op` | 1 | Engine as before |
| `gui/src/layout/engine/grid.rs:305 {closure#0}` | 1 | Engine as before |
| `gui/src/inspect.rs:950 lines` | 1 | Engine as before |
| `gui/src/inspect.rs:913 layout_counts` | 1 | Engine as before |
| `gui/src/paint.rs:1050 retire` | 1 | Engine as before |
| `gui/src/gpu/damage.rs:90 group` | 1 | Engine as before |
| `gui/src/element.rs:983 common_mut` | 1 | Engine as before |
| `gui/src/gpu/path.rs:1046 encode` | 1 | Engine as before |
| `gui/src/gpu/chunks.rs:163 prepare` | 1 | Engine as before |

## Round 2

### Review findings

| Finding | Reproduced before the fix | What the regression now observes |
|---|---|---|
| Range-root restyle | Opening the malformed branch raised the named fault and a later frame faulted again. The sibling disappeared. | A live Scenario varies branch placement and nesting. The slot contains the fault, tears down the rejected child and retains the sibling's text and single setup after the next frame. |
| Decorated first mount | Both bare and decorated scenarios used the production root. The decorated result was `(false, 1, false)` for first-frame emptiness, calls and visible app text. | The body slot explicitly requests a window retry. The real decoration wrapper gives `(true, 2, true)` across client/fullscreen combinations. Ordinary child setup faults still use their own slot. |
| Explicit decorative roles | Seed 0 produced one `item-row-without-position` fault for `Role::Note`. | Generated item and non-item roles check the actual AccessKit tree, item counts and zero faults. The implicit-div fallback still has its own test. |
| Nested items while faulted | Seed 0 exposed a nested ListBoxOption after its outer option became generic. | The nominated row checks its outermost items. A fault triggers a second walk of that row, through those items, to demote every visible descendant item in its list. Recovery restores the authored descendant role. The tests alternate the fault and recovery, vary nesting depth, and check the wrapper's rank and size. Scroll does no extra role walk. |
| Stale fixture reads | Six of the original 28 shown-frame tests failed. Three additional positive assertions failed on the unported fixtures: the fresh click picked 2 instead of 1, both handle IDs were identical, and only the first panic ran. | A fresh click sees the enlarged span in B, while a queued click still sees A. The handle's identity changes beneath the resting pointer. The second source actually panics after the layout hook, and the hook's panic reaches the caller first. |

The control-declaration fixture now opens a branch that creates a new keyed `each` beside an existing text, component and layer. It compares all four existing node IDs before insertion, after insertion and after removal.

### D158 fixture inventory

The source sweep included `crates/*/tests` and in-crate tests. In addition to grep, a read-only syntax-tree pass parsed 234 Rust test-bearing files with method reads among 332 candidate files. It distinguished nested binding, control and handler closures from reads in the body. It does not establish the result of the D158 write-time check, which also sees reads through helpers.

| File | Update under test |
|---|---|
| gui/tests/shown_frames.rs | Offscreen hover at vblank, paragraph text replacement, queued clicks after a size change or keyed insertion/removal, input text size, password masking/reveal, cursor changes, width in the routed-coordinate fixture, box removal and span cursor removal. |
| gui/tests/interaction.rs, dispatch_turn.rs, dispatch_faults.rs | Replacement interaction handle, ordering of hook and structure-source panics, and the shifted pointer target. |
| gui/src/app.rs | Tick the bound text in both fork-cost fixtures and assert the updated string appears. |
| gui/src/component/once.rs | Change the parent width through a binding while the child's setup counter stays at one. |
| gui/src/layout/tests.rs | Reorder the two retained keyed layers with `each`. The position binding reads the row index. The test checks both IDs and the exchanged positions. |
| gui/src/text/tests.rs | Per the approved test scope, feed 1,001 field descriptions to one LayoutTree slot. Every handle change preserves its NodeId, and the final tree has one field claim and one focus entry. |
| primitives/tests/menus.rs | Re-register the navigation viewport and dropdown filter through keyed control updates, retaining the menu and field. |
| primitives/tests/structure.rs, primitives/src/hover.rs | Actually unmount/remount the saved splitter and publish the delayed hover label through a text binding. |

### D159 retained paragraphs

`gui::element::text_spans` supplies the paragraph's string, styled byte ranges, keys and handlers together. `text_bound` delegates to the same layout tracker with a single plain span. A callback belongs to the scope that constructed the bound Text, including when the callback came from a span prepared in a different scope. A failed source evaluation holds the last successful content and actions for live and cold rendering, and reports the component, call site and original diagnostic. Both static append methods reject mixed sources, including `spans` with an empty iterator.

With the source evaluated as a mount-time snapshot, all six initial D159 tests failed. Rebuilding the paragraph with a keyed control updated its display but dropped both queued clicks. With a retained paragraph and span keys deliberately omitted, the seeded referee failed at seed 0, edit 3: the click queued on key 0 went to the new key 3. The owner test also failed before rebinding prepared listeners to the Text's owner. The positive cost test asserts one node resolved, one paragraph shaped and an unchanged NodeId. The code-block stream migration remains with API.

### Verification

Both `tools/check.sh` and `GUI_COLD_CHECK=1 tools/check.sh` passed the locked all-target build, changed-file formatting, clippy, dependency bans and scoreboard ratchets. The targeted test runs produced:

| Target | Plain | Cold |
|---|---:|---:|
| `shown_frames` | 34 | 34 |
| `interaction`, `dispatch_turn`, `dispatch_faults` | 40 + 16 + 1 | 40 + 16 + 1 |
| Component, control, decoration and fork-panic regressions | 98 passed, 1 ignored | 98 passed, 1 ignored |
| Layout, access, handle swap and related root tests | 242 passed, 1 ignored | 240 passed, 1 ignored, plus both fork-cost tests |
| Primitives menus and structure | 64 + 90 | 64 + 90 |
| Delayed hover label | 1 | 1 |

The first parallel plain lib pass observed 9,175 allocations for fixed attributes and 9,174 for bound attributes in the exact-equality test. The complete plain group passed serially with its original assertion and budget. The cold group also passed. The release toast script measured 2,641 allocations for Burst 30 (round 1 measured 2,638), within the D156 ceiling of 2,678. The 1-minute load was 9.99 on 10 CPUs.

The R14 fork-panic test now checks both the D159 component/site prefix and the exact original panic message. Both modes still verify the deferred release ran and the release queue drained. The bound style test changes one span's metrics and observes the new click target without a second evaluation of the paragraph source.

The final `score.py --flows --measure` runs, plain and with `GUI_COLD_CHECK=1`, both exited zero. Each reported 0 legacy sites, 3,058 tests, 41/41 passing flows in each mode, 57 measurement cases, 0 regressions and 0 failed commands. All 96 comparable setup, unmount and binding counts stayed at or below the round 1 values. The scoreboard printed the pre-existing cached verdict of 85/100 (43 hours old). This round did not run a visual verdict.

Round 2 is ready for the two verify-only reviews. The checkout is uncommitted. K8 closure still requires the separate SNAPSHOT-READ workspace sweep to report zero remaining stale reads under D158.

## Round 3 (post-commit sweep)

### D158 sweep fixes

- In `chunk/tests.rs`, `data_made_afresh_each_draw_passes_the_cold_check` now binds the frame label to `tick`. It checks that the drawn label changes from `frame 0` to `frame 1` for fresh series, grid and byte data, alongside the original cold-paint assertion.
- In `clip.rs`, each clipping card in `Sweep::run` binds its radius to the fixture’s signal. The presentation regression checks both live card radii after the input-triggered layout and continues comparing hits against the pixels from the previously presented rounded frame.

- In `text/tests.rs`, `a_focused_field_re_keyed_as_its_value_is_set_shows_its_caret_and_keeps_its_scroll` now selects the field node with `dynamic_view` bound to the key. Both re-keys produce new node IDs, while the original caret and scroll assertions still hold for the same text field handle.

All three named gui library tests passed plain and with `GUI_COLD_CHECK=1`, with the debug snapshot detector enabled.

- Hit 4. In `compose_alloc.rs`, the right list binds its width to `wide`. The test observes its border box grow from 100 to 120 px and verifies that the presented text still shares the same allocation.
- Hit 5. In the same fixture, the card binds its corner radius. Each of the four rounding frames checks the live radius (10 through 13 px) and the original limit of 16 copied property entries. The measured idle and warmed scroll frames each allocated zero bytes across zero allocations.
- Hit 6. In `field/replay.rs`, generated rows use an `each` keyed by row index. A click changes the row count on the existing root. The four default seeds each replayed twice with clean outcomes and identical frame digests.

All three `compose_alloc` tests and the generated field replay test passed plain and with `GUI_COLD_CHECK=1`. The 240 Hz case over 20,009 entries reproduced the pre-fix sweep executable's counts exactly. The measured pass allocated 723 times while filling the timeline, then allocated zero bytes and copied 162 entries. With cold verification active, the same intervals counted 1,119 and 324 allocations respectively, both before and after the port.

- The date and range pickers share one trigger. It binds expansion, both availability levels and the accessible name drawn from the field’s localized options. Before the fix, the release regression clicked a closed trigger and AccessKit still reported `Some(false)`. The regression follows both picker types through opening, closing, becoming unavailable or disabled, and becoming usable again.
- The drawer snapshot came from the overlay fixture. Its mount condition stays true across Open → Kept, so evaluating `presence().render(...)` once left the panel visible. The pre-fix release test observed the same visible node after Escape. The fixture now binds the retained panel’s visibility and inertness to Kept and uses the existing tracked `Drawer::presence` getter.
- Splitter panels now bind their registered reference through the ordinary `node_ref` attribute. The handle resolves its controls relation after deferred registration. The splitter fixtures and the styled resizable panel use that relation directly. A GUI regression changes the ref on a retained node, faults its reader and then clears the ref. It checks the AccessKit targets and the target node’s identity at each step.
- The scroll-area primitive owns the conditions for mounting the bar, thumb and corner. The styled wrapper and test fixtures supply the boxes. A regression exercises the public parts directly, changing the policy, the content height, the track thickness and the enabled axes. The original splitter and scroll-area implementations both failed their new scenarios under the D158 detector.

| File and change | Regression exercised | Plain / cold |
|---|---|---|
| `gui/src/chunk/tests.rs`, bind the drawn frame label | `data_made_afresh_each_draw_passes_the_cold_check` | Pass / pass |
| `gui/src/clip.rs`, bind the two clipping radii | `input_before_a_frame_is_presented_lands_by_the_frame_shown` | Pass / pass |
| `gui/src/text/tests.rs`, remount the input when its key changes | `a_focused_field_re_keyed_as_its_value_is_set_shows_its_caret_and_keeps_its_scroll` | Pass / pass |
| `gui/tests/compose_alloc.rs`, bind list width and card radius | `a_frame_composed_over_a_scene_at_rest_allocates_nothing`, `a_frames_property_trees_copy_what_changed_not_the_trees` and the 240 Hz allocation test | 3 / 3 passed |
| `gui/src/field/replay.rs`, reconcile generated rows after a click | `generated_input_has_identical_outcomes_and_digests` | 4 seeds / 4 seeds passed |
| `primitives/src/date_picker.rs`, bind both pickers’ trigger attributes | `picker_triggers_report_expansion_and_availability_after_mount` | Pass / pass |
| `primitives/tests/overlays.rs`, bind the kept drawer’s visibility and inertness | `a_kept_drawer_hides_its_panel_on_close_and_shows_the_same_panel_on_reopen` | Pass / pass |
| `gui/src/element.rs`, extend the fixed `node_ref` setter to accept a closure returning `Option<NodeRef>` via the normal attribute binding | `a_retained_nodes_ref_can_change_clear_and_recover_from_a_panicking_read`. The old setter rejected the closure. The test checks both AccessKit relations after a swap, a panic and a clear. | Pass / pass |
| `primitives/src/splitter.rs`, `primitives/tests/structure.rs`, `shadcn/src/resizable.rs`, resolve the registered panel live and remove explicit reference overrides | `splitter_handle_controls_the_panel_after_its_deferred_registration` and the two resizable flows in `flow_data` | 3 / 3 passed |
| `primitives/src/scroll_area.rs`, `primitives/tests/structure.rs`, `shadcn/src/scroll_area.rs`, give the primitive sole ownership of bar, thumb and corner visibility | `scroll_area_parts_follow_policy_overflow_and_track_thickness_without_caller_controls`, plus the existing hover, scroll, glimpse, resize and RTL scenarios | Behaviour passed both modes |

`score.py --measure` completed 57 cases with zero regressions and zero failed commands. None of the 32 comparable binding counts rose.

**Shared checkout check.** The final `tools/check.sh` exited 1. The locked all-target build, dependency bans and scoreboard ratchets passed. The formatting step flagged concurrent edits in `gui/src/access/tests.rs`, `gui/src/component/slice_tests.rs`, `gui/tests/repro_k8f.rs` and `primitives/src/menu.rs`. Clippy reported the unused prelude import in `gui/tests/repro_k8f.rs` and the unused `owner_disposed` function in `gui/src/reactive/mod.rs`. The intentional row-panic test lint from the first run was fixed. The final run reported no K8-owned formatting or clippy errors.

**ANNOUNCE snapshot failures.** Across the three full primitive integration targets, each mode had 153 passes and 25 failures. Every failing snapshot differed only by the two appended announcement Log nodes. The breakdown in each mode was `dates` 26 passed / 6 snapshots, `overlays` 46 / 8, and `structure` 81 / 11. The six snapshots in the affected picker, drawer/swipe, splitter and scroll-area subsets were `date_picker_a11y`, `date_range_picker_a11y`, `drawer_a11y`, `toast_limit_a11y`, `splitter_a11y` and `scroll_area_a11y`. ANNOUNCE owns reconciliation. The tracked snapshots retain their original assertions and contents.

### K8 sweep triage

| Reproducer | Cause and disposition |
|---|---|
| `engine::verify::checks_at_generated_boundaries_change_no_live_step` (seed 1) and `list::view::tests::a_virtual_list_check_interrupted_after_its_first_write_leaves_the_engine_as_one_never_checked` | K8 D159 decorates the row binding’s panic. The tests in `gui/src/engine/verify.rs` and `gui/src/list/view.rs` now compare the complete diagnostic, including the actual file, line and column captured at the row binding, its component and the original message. Both failed before this assertion change and passed plain and cold after it. |
| `field_determinism::randomized_collections_are_in_the_order_audit` | K8 added two maps. In `testing.rs`, per-parent child vectors follow model order. In `layout/referee/tests.rs`, keys select model range roots and traversal follows model children. The audit in `gui/tests/field_determinism.rs` now lists both reviewed uses. It failed on exactly those entries beforehand and passed plain and cold afterwards. |
| GUI/Taffy oracle tests in `gui/tests/{block,flex_columns,flex_rows,flex_wrap,grid_rows}.rs` | Pre-existing layout failures. Seven individually selected tests failed. First repros were block seed 13 step 15, flex columns 31/4, absolute and baseline flex rows 1/10, wrapping flex 9/13, and absolute and baseline grid 5/16. Every corresponding Nov 30 11:06 executable passed. Those executables predate LAY-OVERFLOW and LAY-DIRTY. At the K8 boundary the directly tested layout engine has identical Git tree ID `2a2c45edbcf70c0a0bbe52b2632f77a3912e1a70` before and after, and the oracle source, fixtures and locked dependencies also match. This narrows the interval but does not identify the offending layout change. |
| `cell_fields::no_field_holds_a_cell_a_check_could_write_live` | The initial sweep at `e6930963` reported only K8’s `Rows.next_row`. The current run also flagged ANNOUNCE’s `Withdrawal.queue` and `Pipeline.speech`. Its new private `Queue = Rc<RefCell<Speech>>` alias also made the audit match the final identifier of `wgpu::Queue` in `ChunkUpload.queue` and `GpuRenderer.queue`. These two GPU flags were absent from the original sweep. ANNOUNCE owns the alias collision. |

The source audit reproduced `Rows.next_row` from K8 commit `e6930963`. The counter is copied with the fork’s row table. Passing the description and its counter separately to mount lets the cold lookup borrow the row keys while the counter advances. The following patch passed `git apply --check` against the shared checkout. SNAPSHOT-READ holds the file, so application and compilation await its handoff.

```diff
--- a/crates/gui/src/component/control.rs
+++ b/crates/gui/src/component/control.rs
@@ -362,5 +362,5 @@
         Box::new(Rows {
             desc: self.clone(),
-            next_row: Cell::new(0),
+            next_row: 0,
             rows: Vec::new(),
             read: None,
@@ -410,5 +410,5 @@
 struct Rows<T: 'static, K: 'static> {
     /// Mount order within this control. The keyed diff keeps each placement through moves and revival.
-    next_row: Cell<u64>,
+    next_row: u64,
     desc: Desc<T, K>,
     /// The rows, in the order the parent is given them.
@@ -457,5 +457,5 @@
         Self {
             desc: self.desc.clone(),
-            next_row: self.next_row.clone(),
+            next_row: self.next_row,
             rows: self.rows.clone(),
             read: self.read.clone(),
@@ -482,13 +482,20 @@
     /// a scope of its own under the node's. `None` when the view panicked
     /// in a turn (held, [`Self::held`]).
-    fn mount(&self, me: Id, scope: Scope, key: K, occ: u32, item: T, index: usize) -> Option<Kept<T, K>> {
+    fn mount(
+        desc: &Desc<T, K>,
+        next_row: &mut u64,
+        me: Id,
+        scope: Scope,
+        (key, occ): (K, u32),
+        item: T,
+        index: usize,
+    ) -> Option<Kept<T, K>> {
         let namespace = with_tree(|tree| tree.get(me).map(|node| node.namespace))?;
         // A structural placement can be reproduced in another window or thread.
         // The generational instance and scope remain the identities for callbacks.
-        let serial = self.next_row.get();
+        let serial = *next_row;
         let ident = path_step(namespace, serial);
-        self.next_row
-            .set(serial.checked_add(1).unwrap_or_else(|| crate::engine::exhausted_ids()));
-        let view = Rc::clone(&self.desc.view);
+        *next_row = serial.checked_add(1).unwrap_or_else(|| crate::engine::exhausted_ids());
+        let view = Rc::clone(&desc.view);
         let place = Place {
             key: key.clone(),
@@ -496,5 +503,5 @@
         };
         let mut made = None;
-        let inst = mount_row(me, scope, ident, self.desc.name, || {
+        let inst = mount_row(me, scope, ident, desc.name, || {
             let item = Signal::new(item);
             let place = Signal::new(place);
@@ -949,5 +956,5 @@
                 continue;
             }
-            match self.mount(me, scope, key.clone(), o, item, index) {
+            match Self::mount(&self.desc, &mut self.next_row, me, scope, (key.clone(), o), item, index) {
                 Some(row) => rows.push(row),
                 None => self.held.push((key.clone(), o)),
@@ -983,5 +990,13 @@
                 order.push(id);
             } else if !self.held.iter().any(|(k, h)| k == key && *h == o)
-                && let Some(row) = self.mount(me, scope, key.clone(), o, item, order.len())
+                && let Some(row) = Self::mount(
+                    &self.desc,
+                    &mut self.next_row,
+                    me,
+                    scope,
+                    (key.clone(), o),
+                    item,
+                    order.len(),
+                )
             {
                 order.push(row.inst);
@@ -1779,5 +1794,5 @@
     let mut state = Rows {
         desc,
-        next_row: Cell::new(u64::try_from(n).unwrap_or_default()),
+        next_row: u64::try_from(n).unwrap_or_default(),
         rows,
         read: None,
```
