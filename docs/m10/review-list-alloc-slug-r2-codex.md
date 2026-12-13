# LIST-ALLOC-SLUG round 2 Codex verification

**PASS. The r1 empty-tail-splice finding is FIXED.** I ran all four filtered tests on macOS with `SHADCN_RS_AGENT=LIST-ALLOC-SLUG`. Four passed plain and four passed with `GUI_COLD_CHECK=1`.

| Check | Evidence |
|---|---|
| Empty tail splice | The kept `empty_tail_splice_keeps_height_reader_asleep` uses the same settled 100-row list, effect, splice and frame as my r1 repro. In r1 I observed two effect runs in both modes. The engineer also records the kept test failing on r1. In r2 I observed the kept test pass in both modes with the row at 20 px and exactly one effect run. `record_height_structure` advances the revision only when the roots differ. |
| Unchanged-root generator cases | `class2_9_11_13_57_59_seeded_scroll_outputs` runs an empty splice at a generated index, syncs the existing count of 1,000, then cancels a reverse reorder and returns the original loan. Each operation drives its own frame and checks that the subscribed effect count stays unchanged. |
| Laid-out edit allocations, #1135 | `ten_edits_after_laid_out_frames_allocate_nothing` drives a 10,000-row virtual list through 60 windows, returns to row zero and requires more than 2,000 height runs. In each of ten rounds it measures the first height adjustment after the preceding frame, drives another frame, and reads row 2’s bounds from the laid-out frame. The row alternated between 24 and 25 px and all ten edit counts were zero. The fixture schedules the window notification before the counter and renders the frame afterward. |
| Idle Slug release | `class46_staggered_glyphs_are_released_in_one_idle_wake` uses glyphs at 0, 300 and 600 ms. The renderer requested its sole glyph wake at 1,600 ms, released all three there and returned no further deadline. `Slugs::next_wake` uses the latest expiry while the cache has pending entries. |

The permanent scenarios are in [list_outputs.rs](../../crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs) and [slug.rs](../../crates/gui/src/gpu/slug.rs). The original red runs are recorded in the [r1 review](review-list-alloc-slug-r1-codex.md) and the [r2 handoff](list-alloc-slug-handoff.md).
