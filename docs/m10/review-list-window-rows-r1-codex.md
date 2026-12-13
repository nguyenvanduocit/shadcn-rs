# LIST-WINDOW-ROWS round 1 · Codex

**FAIL.** Four independent checks failed on the r1 tree, plain and with `GUI_COLD_CHECK=1`. The five permanent `row_budget_` tests passed in both modes.

## IMPORTANT · End-follow can leave the last visible row offscreen

`end_command_shows_the_positive_tail_after_zero_run` used a 24 px viewport, a 24 px white first row, 1,024 measured zero-height rows, a 24 px black last row and zero prefetch. After `scroll_to_end()` settled, `is_at_end()` was true and the viewport top was 24 px. The built interval was `1..26`, and pixel (50, 12) was white. As a control, `scroll_to_row(1025)` produced `1001..1026` at **the same 24 px offset** and the pixel was opaque black. This also reproduced in release.

`following_tail_growth_shows_the_new_positive_row` reproduced the same blank viewport without an explicit jump. Starting at the end with follow enabled, the last row grew from 0 to 24 px and the test supplied that height to the list. Both `follows_tail()` and `is_at_end()` stayed true.

`top_for` selects the end pixel, while `compute_at` still chooses the preferred row from the old anchor. `bound_window` starts at the leading zero-height row and spends the visible allowance there. The pixel offset can therefore reach the end while the last positive-height row has no slot. See `crates/gui/src/list/virtual_list.rs` lines 1468, 1517, 1650 and 3044.

## IMPORTANT · An index-only reveal moves the viewport and disagrees with the cold source

`index_reveal_survives_a_resting_frame` used a 24 px viewport, 24 px prefetch, a 24 px first row, 1,024 measured zero-height rows and a 200 px last row. From top 0 and window `0..281`, it called `scroll_into_view(800)` once. Row 800 was at pixel 24, exactly on the viewport boundary. The plain run moved the top from 0 to 24 and mounted `776..1026`, with row 1025 as anchor. With the debug cold check, the reveal failed during settle. The structural referee found key 745 in the source and missing from the mounted rows.

`scroll_into_view_inset` explicitly selects the index-only branch at this boundary and requests the old pixel offset. `bound_window` chooses a slice around the requested row. Final placement writes the anchor derived from the applied boxes, and the next source evaluation plans from that anchor. The actual mounted keys and the keys produced by the source then differ. See `crates/gui/src/list/virtual_list.rs` lines 1650, 1789, 2999, 3575 and 3714, and `crates/gui/src/component/control.rs` line 1352.

## IMPORTANT · Zero prefetch mounts 257 rows in the settled #1154 fixture

`zero_prefetch_1154_starts_with_only_the_visible_row` installed measured heights through `lend_heights` and `reorder_with`. The list had a 401 px first row, 1,024 zero-height rows, a 500 px last row and a 400 px viewport. With prefetch zero from creation, the settled window was `0..257`. Counting named row nodes in the actual frame independently found **257 mounted rows**. Only row 0 intersected the viewport. `zero_prefetch_1154_releases_prefetched_zero_rows` separately changed prefetch from 400 to zero after settling and again counted 257. The from-creation case also failed in release.

`viewport_height` supplies the provisional first viewport before placement. Once an existing window covers the new pixel interval, `compute_at` can retain it. At the trailing edge, `bound_window` permits the old end to extend to `stop + MARGIN_ROWS` even when the trailing pixel margin and reach are both zero. The permanent planner probe checks keys before installing its previous plan as the live window. See `crates/gui/src/list/virtual_list.rs` lines 1340, 1585, 1663–1666 and 4350.

## IMPORTANT · A device-scale change keeps the previous display's row cap

`scale_change_recomputes_the_visible_slice` drove `Pipeline::draw_with` and a headless renderer on one mounted list. With 1,026 measured zero-height rows, no prefetch and a 24-logical-pixel viewport, the initial 2× frame mounted 49 rows. Switching from 200×48 at 2× to 100×24 at 1× kept the logical size fixed. After three frames, **49 rows were still mounted against a limit of 25**. The test counted both the published window and named nodes in the frame. The `list_measure` hook ran three times during initial placement and zero times across the scale change. The reverse transition independently kept 25 rows at 2×, where the fresh window held 49.

`draw_frame` forwards the new scale to the input state. Placement delivers it through `ScrollLayout`, and `ListState::laid_out` updates `row_budget.visible` only when that hook runs. A scale-only change in this fixture never reached that update. See `crates/gui/src/app.rs` line 1423, `crates/gui/src/layout/place.rs` line 828 and `crates/gui/src/list/virtual_list.rs` line 3343.

## Other checks

- The independent seeded frame model checks row identity and height against explicit limits at 1×, 1.5× and 2×. Each case starts at its chosen scale. The all-zero rest test, zero-height alignment test and focused-row pin test passed plain and cold. A separate `Stick::Row` repro kept row 800 in the window after a resize at 1.5×.
- The real primitive fixture `a_virtual_listbox_of_a_million_options_walks_its_data` passed plain and cold. End brought a previously unbuilt option into view, and PageUp returned to the first option. Home and PageDown use the same first/last index intents in `crates/primitives/src/keymap.rs` lines 164–167. The zero-run boundary failure above occurs downstream in the list's indexed reveal.
- The seeded scenario sent an End key and an AccessKit `ScrollIntoView` action to a pinned row. That action demonstrates reachability outside the scrolling interval for a row that still has a published node ID. A never-mounted index has no such ID in this test. `access::target` resolves through the current frame, and the list's reveal hook searches its built keys and pins. See `crates/gui/src/access.rs` line 237 and `crates/gui/src/list/virtual_list.rs` line 2713.
- The multi-command debug fixtures emitted one budget diagnostic per list, identifying the declaration, node path and subpixel count. The release repros emitted none. The reporting branch records the count on the live state and excludes forks.
- **Cost and #1156.** The release steady-hook fixture reported zero setups, unmounts, bindings, measurements, handle visits, list steps and plan visits in both modes. With 1-minute machine load below 10 logical CPUs, three current-tree release runs measured 92,849–93,114 instructions for 1k rows, 92,779–93,420 for 100k, and 88,655–88,918 for the flat control. All three runs passed. Normalizing the handoff's before/after ratios by the flat control gives −0.19% (1k), −0.58% (100k), −0.30% (pointer) and +0.41% (focus). The measurements are consistent with a common shift. A matched pre-change executable was unavailable for an interleaved before/after comparison, so attribution remains open.
- **PLAUSIBLE · D453 cost on longer ordinary windows.** The fast return uses an integer length check. A longer candidate enters `bound_window` even when all rows have ordinary heights and each side already fits. That path performs extra extent-tree seeks before collecting keys. The resting measurements execute zero plans and therefore cannot verify the per-call comparison budget for this path.

All cargo runs used `SHADCN_RS_AGENT=LIST-WINDOW-ROWS` and explicit filters. The temporary repro file was removed.
