# SELECT-OPEN-ALLOC r2 brief (fix round)

r1 verdicts: Codex FAIL with 2 IMPORTANT findings (`docs/m10/review-select-open-alloc-r1-codex.md`). Claude PASS
with 1 NIT (`docs/m10/review-select-open-alloc-r1-claude.md`). Cap 3. Round 2 fixes; only the kept reviewers verify.

## Fix 1: a picture panic leaves the old empty display (Codex IMPORTANT 1, failure class 1, panic part-way)

`Painter::chunk` writes the new input into the retained entry (`in_space_into`) before it calls the app's
`Picture::draw`. If `draw` panics, the replacement display is never published. The cache then pairs the new input with
the old empty display, so even a full resend reuses it.

Codex repros:
- `recovered_picture_frame_shows_black_at_center`: pixel (20, 20) stays white. Cold mode reports "1 chunks shown
  against 2".
- `retry_after_picture_panic_matches_fresh_recording`: 0 black rectangles, where a fresh painter records 1.

Relevant code: `crates/gui/src/paint.rs` lines 3441, 3493, 3515, 3554 and 4436.

The order bug predates this task, but the r1 scratch path for previously empty chunks also goes through it, and the
file is claimed. Fix it at the root: publish the input and the display together, after `draw` returns. Alternatively,
invalidate the entry when an unwind passes through, so the retry records fresh. Both repros must turn green, plain and
cold.

The threat model (AGENTS.md): ordinary wrong app code, such as a panic in `draw`, must leave the engine correct.

## Fix 2: the font family scratch keeps its peak capacity (Codex IMPORTANT 2, class 13 growth)

`TextSystem::family_names` grows to fit the longest font stack ever shaped, and `end_frame` never trims it. In the
repro, 32,768 names leave 1,572,768 B on the heap even after 64 ordinary frames and a return to a one-name list.

Trim or shrink it the way the other drawing buffers age in `end_frame`. The recovery row must come back to the
baseline after 64 ordinary frames. Relevant code: `crates/gui/src/text/mod.rs` lines 505, 713–730, 992 and
3066–3079.

## NIT (Codex and Claude): the generator cannot see stale scratch

In `crates/gui/src/text/tests/cluster.rs:370-374`, give the run a first face whose advances differ from the
paragraph's, for example `FontFamily::GEIST_MONO` over INTER. Show that the broken variant (drop `stack.clear()`)
goes red.

## Rules

- Write a red test first for each fix. Use the reviewers' repros as regression tests in your own test files.
- Name one broken variant per fix.
- Keep the budget: at most 2029 and 2027 allocations, 9 bindings, 0 setups and 0 unmounts.
- Claimed paths are unchanged. Claim any new test file first.
- Prefix every cargo command with `SHADCN_RS_AGENT=SELECT-OPEN-ALLOC`.
- Run only filtered tests, plain and with `GUI_COLD_CHECK=1`. Run `tools/check.sh <paths>` at the end.
- Append an r2 section to the handoff with merge paths and a contract-tests line.
