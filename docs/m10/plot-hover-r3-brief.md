# PLOT-HOVER round 3: fix brief (orchestrator, 2026-12-01, engine lane, last round)

Round 2 verify results:
- Claude: PASS.
- Codex (`docs/m10/plot-hover-r2-codex.md`): FAIL on one item, **cost**.

All five repros and D149 conformance passed. This round fixes the cost item only. Change nothing else.

## The finding

`compositor::under()` (`crates/gui/src/compositor/mod.rs:1076`) runs `frame.drawings.get(&h.target.key)` for every hit, including hits on ordinary nodes. The wake comparison at about line 1195 calls `under()` on both frames, so each new presentation over an ordinary node searches the drawing table twice. The bound in the brief is one content-kind check over a non-drawing, and no table search.

## Fix

- The hit result must say whether its target's content is a drawing. Use a flag or a content kind carried on the hit record or the shown node. It must be set where the hit data is already built, with no new lookup.
- Look up `frame.drawings` only when that check says the target is a drawing.
- Ordinary nodes keep their size. If a node record grows, use a spare bit or field and show that `size_of` does not change.

## Test

Add a test that fails before the fix and passes after:
- Rest the pointer over an ordinary node.
- Present a new frame.
- Assert that the drawing table was searched 0 times. Use a debug or test counter, the way other counters in gui work.

A drawing hit must still work. The existing `plot_marks` and `shown_frames` tests cover that.

## Run

Run each of these plain and with `GUI_COLD_CHECK=1`:
- `--test plot_marks`;
- `--lib chunk`;
- `--test shown_frames`;
- `boxes_moving_under_a_resting_pointer`;
- `cargo test -p shadcn --test content_measure -- --ignored`.

Also run gui clippy, rustfmt on your files, and `score.py --measure`.

Add a "Round 3" section to `docs/m10/plot-hover-r1-report.md`. Don't commit. Your claims are unchanged.
