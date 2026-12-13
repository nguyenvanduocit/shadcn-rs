# LIST-WINDOW-ROWS r2: Claude verify-only

**Verdict: PASS.** All r1 findings are FIXED. The rebuilt repros pass 4/4, both plain and with `GUI_COLD_CHECK=1`. The
repro file has been deleted.

## 1. r1 findings

### IMPORTANT 1: FIXED

Fixture: 4,000 rows of 24 px, with rows 40..3039 at 0 px, in a 400 px viewport, using default prefetch.

- **Wrong landing.** `scroll_to_row(30)` settles with top at 720 and row 30 at y=0. No sample is blank.
- **Frozen wheel.** Twelve +24 px steps each move exactly 24 px (744 → 1008). Two -24 px steps go 984 → 960.
- **Blank at top 960.** The window is 23..3074, and 0 of 50 samples are blank.
- **Cold mismatch.** The structural referee raises nothing, either at the jump or on any wheel step.
- **Head fixture** (8 px, 120 zero rows, 500 px, in a 25 px viewport; prefetch 0 and 400). After
  `scroll_into_view(118)` the pixels are unchanged, top stays at 0, and row 118 is built. Three rest frames do not move
  the window.

### IMPORTANT 2: FIXED

- No fault is printed for 3 px rows in a 1,000 px viewport, or for 24 px rows in a 7,000 px viewport.
- When the 3 px list collapses to 0 px, exactly one fault fires, naming the site:
  `... at crates/gui/tests/repro_list_window_rows_claude.rs:166:13 left rows below one device pixel unbuilt`.
- The fault fires once per list.

### NIT 1: FIXED

`class64_seeded_zero_runs_choose_rows_from_geometry` (`windowed/tests/row_budget.rs:645-775`) draws from these shapes:

- `CLAUDE`: 40×24, 3,000×0, 960×24
- `PROBE`: 401, 1,024×0, 500
- `HEAD`
- `HALF`: 1,500 rows of 0.5 px
- 24, 1,024×0, 24

It runs them at scales 1, 1.5 and 2, including switches between scales, at prefetch 0 and at the default. All 19
`row_budget::` tests pass, plain and cold.

## 2. Referee independence (class 11): YES

- `Fixture::check` and `check_pixels` (lines 235-383) compute row tops as a prefix sum over the test's own heights and
  apply rules 1-3 themselves. They never read `ExtentTree`, `compute_at` or the selection code.
- They check the mounted rows, each row's y and height, the anchor, and pixel read-back.
- `row_budget_frame` has been deleted, and `list_outputs.rs` matches HEAD again.

## 3. Deviations from D455

None of them breaks a repro or cold equality. All repro fixtures hit the slow path, and the whole `row_budget` module
passes cold.

## 4. The two red tests

### #1158 (`frame_slot_measure`, cold): predates this task

- `frame_alloc` is 1,246 / 12,028 / 45,901, each exactly 5 over the ceilings 1,241 / 12,023 / 45,896 that ef651096 set
  on 2026-12-11.
- The fixture (`frame_slot.rs:352`) has no list and no scroller, so the r2 list code never runs.
- The r2 edits to `scroll.rs` and `place.rs` add a field that only scrollers build. The `layout/mod.rs` block collects
  an empty Vec, which does not allocate.
- I did not pin down which later layout commit introduced the +5.

### #1159 (`list_anchor_referee_catches_over_deferring_widening`): very likely predates this task, not proven

- The test panics at `tests.rs:1631` on `.unwrap()` of `None`. Under `DefersRebuild`, `app.rs:1246` returns from
  `pass_aligned` before the scroll layout is published.
- r2 changes no line in `pass_aligned` or in the publish path.
- The fixture uses 2 px rows, so it takes the unchanged fast path. The two sibling tests pass.
- The last commit that recorded `list_anchor_*` as passing is 9328b80c. Later scroll and layout commits did not run
  these tests.

Failure classes re-checked: 11, 20/37, 34, 64.
