# LIST-WINDOW-ROWS r2: Codex slot (D456, fresh Claude reviewer), verify-only

**Verdict: PASS.** All four Codex r1 findings are FIXED. Each was rebuilt independently on the public API and run
plain and with `GUI_COLD_CHECK=1`; the output was identical in both modes, `6 passed`. All five broken variants are
caught. There is one NIT, on the cost claim.

How the repros were built: heights through `lend_heights`/`reorder_with`, rows counted as named nodes in the real
frame, pixels read back with `shot`, and scale switched through `Pipeline::draw_with` on a headless renderer.

## Codex r1 findings

1. **`end_command_shows_the_positive_tail_after_zero_run`: FIXED.** Rows: 24, then 1,024 zero-height rows, then 24, in
   a 24 px viewport with prefetch 0. Result: `END: at_end=true top=24 window=1..1026 rows=25 pixel=[0,0,0,255]`. The
   black tail is painted. Follow-end with the tail growing from 0 to 24 is also fixed.
2. **`index_reveal_survives_a_resting_frame`: FIXED.** Rows: 24, then 1,024 zero-height rows, then 200, with prefetch
   24, followed by `scroll_into_view(800)`. Top stays 0 across three rest frames, where r1 moved it to 24. The cold
   run reports no missing key. The 257 rows are correct under D455.
3. **`zero_prefetch_1154_starts_with_only_the_visible_row`: FIXED.** Prefetch 0 from the start gives 1 row (r1 gave
   257). Going from prefetch 400 back to 0 releases rows down to 1.
4. **`scale_change_recomputes_the_visible_slice`: FIXED.** 2× gives 49 rows, 1× gives 25, and 2× again gives 49. The
   fix is a PLACE mark on scroll containers when the scale changes (`layout/mod.rs:1906-1917`) together with
   `ScrollLayout.scale` (`place.rs:828`, `scroll.rs:38-39`), read in `laid_out` (`virtual_list.rs:3767-3775`).

The engineer's tests in `row_budget::` pass 19/19 plain and 19/19 cold, and match the r1 setups apart from minor
differences.

## Broken variants (5/5 caught, plain and cold)

| Variant | Caught at | Output |
|---|---|---|
| CachedScale | `row_budget.rs:625` | 49 vs 25 |
| FromAnchor | `row_budget.rs:434` | 960 vs 744 |
| ContiguousCut | `row_budget.rs:448` | `[40..441]` vs `[40..424, 3040..3057]` |
| TopToBuilt | `row_budget.rs:487` | sub-pixel gap placement |
| ZeroMarginBuilds | `row_budget.rs:602` | 513 rows vs `[0]` |

## NIT (long-term): the "no tree seek" claim is false

The comparison count holds. `select`'s fast path (`virtual_list.rs:1915-1930`) does not seek.

But its inputs come from `Visible::at` (`virtual_list.rs:1855-1880`), which runs two O(log n) seeks,
`ext.first_reaching(top)` and `ext.row_at(end)`, for every list on every exit of `compute_at`. That is 2 extra seeks
per window computation, never per row. Steady frames do no list work.

Cheap fix: check `w.last - w.first <= min(V, MARGIN_ROWS)` before any seek.

## Outside this verdict

D457 (17:15) came after the r2 code. The tree still has `KEPT_ROWS` (`virtual_list.rs:145`, used at `1905-1911`) and
the referee clause about edge rows at prefetch 0. The D458 probe has not been done.

Classes probed: 64, 11, 13.
