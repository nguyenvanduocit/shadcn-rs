# LIST-ALLOC-SLUG r1

## Published heights and Slug lifetime

The settled list keeps one extent tree. Its tracked height revision and the prior value of one edited row preserve the old publication until feedback accepts the next pass. A structural change, second distinct edit or read between passes materializes the prior root. A deferred publication can install its captured root even after a later live edit. Single-row operations update and merge runs in place. The 10k-row regression reads the real published height on both sides of each publication. Ten live edits allocated 87 times on the original implementation and zero after the change. The seeded output generator also varies the rendered height and checks the presented row and the adjacent prefix offsets.

Slug entries expire one second after last use on the presentation clock. Drawing and capture sample the clock. Idle renderers request the earliest Slug or spare-layer deadline from the compositor. Expiry frees glyph ranges and releases an empty grown buffer and its bind group. In the red case, 90 frames in 90 ms evicted the glyph. The fixed case retains it, expires it at one second without a draw, and renews the deadline on reuse. A headless capture after two idle seconds returns a grown arena to its original capacity.

## Select release measurements

| First selected option | 1,000 rows | 10,000 rows |
|---|---:|---:|
| Recorded at 6a899f9c | 1,933 | 1,931 |
| SCROLL-OUTPUTS handoff with concurrent L2F layout changes | 2,384 | 2,381 |
| 703d86da before this edit, with shared IMA-KEYS edits | 2,389 | 2,386 |
| Same checkout after this edit, scoped slice score | 2,271 | 2,269 |
| Maximum under the 5% criterion | 2,029 | 2,027 |

All four final first-open cases ran nine bindings. Deep selection cost 2,292 frame allocations at both sizes. Both row-zero results remain 242 allocations above the ceiling. PERF-DX #1134 owns the residual budget and the comparison across 290cfed4, e727091c and 53184a1c. The recorded score history and L2F-BASELINE handoff have no isolated release Select figures for those three revisions. The SCROLL-OUTPUTS review's debug primitive control differed by two allocations at row zero and zero at row 9,000. These records leave the introducing commit open. See `docs/m10/measures.tsv:71398`, `docs/m10/scroll-outputs-handoff.md:55`, `docs/m10/l2f-baseline-handoff.md:168` and `docs/m10/review-scroll-outputs-r1-codex.md:44`.

The release DHAT probe used the same 1k-row fixture and began after the open command, immediately before the first frame. Across all threads it counted 5,917 allocations. Of the 3,748 on the fixture thread, 1,456 occurred in headless commit. The remaining 2,292 include fixture and frame-report costs. Grouping each stack by its nearest GUI function gives the following counts. They describe this revision and cannot identify a historical delta.

| Nearest GUI function | Allocations | Nearest GUI function | Allocations |
|---|---:|---|---:|
| `TextSystem::shape` | 526 | `Painter::blank` | 246 |
| `break_fit` | 234 | `TextSystem::piece_as` | 179 |
| `properties` | 174 | `TextSystem::draw_with_marks` | 167 |
| `TextSystem::break_piece` | 130 | `ListState::plan` (option keys) | 109 |
| `Painter::chunk` | 66 | `LayoutTree::collect_row_roles` | 59 |
| `jobs_run` | 54 | `stack::preliminary` | 38 |
| `overflow::Union::edit` | 18 | Other GUI and fixture sites | 292 |

Overflow indexing accounts for 549 allocations across all threads. Only 18 of those are in the UI-thread column. The remaining issue's acceptance requires an isolated historical comparison and recovery to the 5% ceilings, or explicit acceptance by performance-dx-lead.

The local trace is `docs/m10/list-alloc-profile.output` (DHAT JSON, ignored by git). The temporary probe used `select_page(1_000, open, Some(0))` at 800 × 600 and scale 1, settled the closed scene, opened it, then profiled one call to `scene.frame` with untrimmed stacks. The probe has been removed from `slice_measure.rs`.

## Verification and merge paths

Both red regressions were reproduced plain and cold. The 14 filtered GUI tests then passed in both modes. They cover the extent-tree vector oracle, six seeded list-output and feedback cases, equal-extent height changes, fourth-pass publication, deferred publication, a hidden list, allocation counts, and both Slug scenarios. The slice and steady-list score harnesses recorded 31 and one cases respectively, with zero regressions and zero failed commands. The guard records #1075 and the list-height portion of #1117 as fixed. PERF-DX #1134 remains open.

The filtered release Select fixture reproduced the recorded allocation counts in both invocations, plain and with `GUI_COLD_CHECK=1`. The scoped `tools/check.sh` passed, including all-target GUI Clippy and the generic-edge scan.

- `crates/gui/src/list/extent_tree.rs`
- `crates/gui/src/list/virtual_list.rs`
- `crates/gui/src/list/virtual_list/outputs.rs`
- `crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs`
- `crates/gui/src/gpu/frame.rs`, `crates/gui/src/gpu/mod.rs`, `crates/gui/src/gpu/slug.rs`
- `docs/m10/measures.tsv`
- `docs/research-2026-12-13-list-alloc-slug.md`
- `docs/m10/list-alloc-slug-handoff.md`

## r2 on e1d9451f

All three new regressions and the extended generator failed on r1, plain and cold. The empty splice ran the height reader twice. Each of ten first edits after a real 10k-row frame allocated six times. Three staggered glyph uses requested a wake at 1.0 s with the last glyph due at 1.6 s. Seed 0 also woke on a generated empty splice.

Structural commands compare the actual extent roots before and after the operation. A point write records a change only when its measured value changes. The empty-splice reader now runs once. The generator also checks a same-count update and a cancelled reorder that returns the original root.

Coordinates and published heights share the same snapshot representation. A settled window reads its live index. The first point write stores its previous value inline, and a structural change or second distinct edit preserves the older geometry. Layout releases the previous coordinate snapshot after it consumes the anchor and before it measures the new rows.

The #1135 regression scrolls a real 10k-row list through 60 windows, then calls `adjust_row_height` and presents the changed row in each of ten rounds. Scheduling the window notification separately moves its two allocations outside the edit counter. Restoring the r1 coordinate root at its two original sites produced six allocations per edit in this fixture, both plain and cold. With the fix, every edit allocated zero and each presented row had its requested height. The guard records #1135 as fixed.

Drawing sweeps Slugs by individual deadlines. The idle compositor requests the latest deadline and releases all remaining glyphs together. Uses at 0, 300 and 600 ms produced one wake at 1,600 ms, after which the cache was empty and the renderer requested no further wake.

**Referee checks.** Disabling the second-row freeze exposed 25 px where seed 0 expected the previously published 20 px, and prematurely marked row 7 measured in the deferred-publication test. Omitting bind-group release kept the grown buffer's binding live. Omitting expiry at frame start retained an expired glyph on the next draw. The respective tests caught each variant both plain and cold.

The scoped scores on e1d9451f covered 31 slice cases and one steady-list case, with zero regressions and zero failed commands. All eight steady-list counters were zero. First-option release Select used 2,344 and 2,342 frame allocations at 1k and 10k rows. Repeating the release fixture with the r1 coordinate root restored on this same checkout gave identical counts. The whole-frame budget remains with PERF-DX #1134. The merge paths above also cover r2.

All 32 filtered GUI unit tests passed plain and with the debug cold referee. These include list coordinates, seeded list outputs, the allocation regressions, glyph expiry and both spare-layer rest tests. The separate `class13_list_heap` integration test passed the release heap allowance and the debug cold run.

The scoped `SHADCN_RS_AGENT=LIST-ALLOC-SLUG tools/check.sh` passed on the listed merge paths at e1d9451f, including all-target GUI Clippy and the generic-edge scan.

contract-tests: empty_tail_splice_keeps_height_reader_asleep, ten_edits_after_laid_out_frames_allocate_nothing, successive_height_publications_leave_single_row_edits_unshared, deferred_publication_keeps_the_captured_height_until_the_next_pass, a_list_without_a_feedback_pass_keeps_one_published_snapshot, class2_9_11_13_57_59_seeded_scroll_outputs, class46_staggered_glyphs_are_released_in_one_idle_wake, class46_slug_survives_fast_frames_and_expires_at_rest, class46_capture_reclaims_the_expired_glyph_arena_without_a_present, spare_layer_textures_are_let_go_after_a_rest, spare_layer_textures_are_returned_once_the_thread_rests, class13_list_heap
