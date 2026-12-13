# LIST-ALLOC-SLUG r2 brief

Round 2 of 3, engine lane. Round 2 is verify-only for the reviewers, so get this round complete.

r1 verdicts:
- Codex FAIL, one IMPORTANT: `docs/m10/review-list-alloc-slug-r1-codex.md`
- Claude PASS, with P1, two NITs and #1135, which is pulled into this task: `docs/m10/review-list-alloc-slug-r1-claude.md`

## 1. An empty tail splice wakes height subscribers (Codex IMPORTANT)

- **Repro.** On a settled 100-row list, run `list.splice(list.len(), 0, 0)`. An effect that reads only `row_height(0)` then runs a second time.
- **Cause.** `ListState::splice` calls `before_structure` unconditionally (`virtual_list.rs:2947`), and that bumps the revision (`outputs.rs:165`). The sum-tree splice makes zero edits and the root is identical, but `outputs.rs:374` publishes because the revision changed. The r1 base compared persistent roots with `ExtentTree::same`.
- **Fix.** Equal publications must leave their readers asleep (ADR-0054 §2.6). A command that leaves the published tree untouched must not change the height signal. Either judge by root identity or content, or bump the revision only when the tree actually changes. Pick one rule and apply it to every mutation site.
- **Tests.**
  - Make the Codex repro a permanent test: `empty_tail_splice_keeps_height_reader_asleep`.
  - Add the unchanged-root case to the seeded list-output generator: empty splices, count set to the same value, and a reorder that cancels out.

## 2. #1135: the first height edit after each frame still copies the sum-tree path

- **Cause.** `Coordinates.extents = s.extents.clone()` (`virtual_list.rs:3237`, `:3645`) shares the live root after every measured pass and every plan.
- **Measured.** On 10k rows, the first edit after a frame costs 8 allocations; ten rounds cost 80.
- **Why r1 missed it.** The r1 fixture had no laid-out window.
- **Fix.** Use the same root fix as #1117: the coordinates must not hold a clone of the live root that forces the next edit to copy. Name the mechanism.
- **Test.** Edit then frame, ten rounds, on a real laid-out 10k-row list: 0 allocations for edits after a frame. This test must fail on r1.

## 3. P1: idle Slug release in one wake (class 46)

- **Problem.** `Slugs::age` returns the earliest remaining due, so the idle compositor wakes once per distinct due.
- **Fix.** Wake once per rest, at the latest due or at rest start + `KEEP_NS`, then release everything that has expired.
- **Test.** Inside the `gpu::slug::tests` module, with the scripted clock: glyphs used at 0, 300 ms and 600 ms are released by a single rest wake, and no further deadline remains.

## 4. NITs

- **Generator.** A test must catch a removed "second distinct edit freezes" branch in `HeightChanges::before_row`. Add multi-row edits to the generator, plus a check for `!is_measured(7)`.
- **`class46_capture_reclaims…`.** It must also catch an omitted `bind_groups.slug = None`. Observe that the bind group was released, not only `slugs.bytes()`.
- **Fast-frames test.** Also drive the `begin` → `age` path.
- **contract-tests.** Add `spare_layer_textures_are_let_go_after_a_rest`, `spare_layer_textures_are_returned_once_the_thread_rests` and `class13_list_heap`.

## Rules

- Every new test fails on the r1 code and passes now, both plain and cold.
- No measure REGRESS. `steady_list_hook_counts` stays at 0.
- Use `SHADCN_RS_AGENT=LIST-ALLOC-SLUG` and filtered tests only. Finish with the scoped `check.sh`.
- Add an "r2" section to `docs/m10/list-alloc-slug-handoff.md`.
