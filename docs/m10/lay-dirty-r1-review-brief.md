You are an independent QA reviewer for an engine-lane task (AGENTS.md, D112). This is round 1, so hunt once.

Repo: /Users/firegroup/projects/shadcn-rs (a Rust GPU GUI library; crates gui ← primitives ← shadcn). The working tree is uncommitted.

## Rules

READ-ONLY, with one exception for check tests (below):
- Do not edit any other file.
- Do not change git state, run cargo clean, or create extra target dirs.

Other agents are editing at the same time. Their failures are not this review's to judge:
- TAB-AFTER-REF: gui `focus.rs`, `layer.rs`, `element.rs`, `frame.rs`, `binding.rs`, `write.rs`, `component.rs`, and three hunks in `layout/mod.rs` (`Extra::tab_binding`, its initializer, `held_values`).
- PORT-overlay and PORT-menu: primitives and shadcn.

## Task

LAY-DIRTY (issues 150 and 154; D127, D128, D129, ADR-0042). Each parent keeps a changed-child index list:
- `settle` takes indices;
- the count, float, out-of-flow and height-read summaries update by delta;
- `relayout` and the failed-verify sweep run from the indices;
- `patch_children` touches only the changed slots;
- the list is cleared on a structural change and on unwind.

**Out-of-flow re-placement.** A single positioned box is re-placed without the containing block rerunning over every child. Positioned edges in the overflow union can be removed. A cache hit at an intermediate ancestor sees a moved static position.

**Goal.** For a one-row edit, `layout_scan`, `layout_calls`, `layout_misses` and `overflow_walk` are equal at n = 100, 1k and 10k. D128 budgets: an in-box rename is at most 4 calls / 2 misses, an equal-width rename at most 2 / 1.

Read:
- `docs/m10/lay-dirty-brief.md`;
- `docs/m10/lay-dirty-r1-report.md`;
- `docs/research-2026-11-30-lay-dirty.md`;
- ADR-0042.

The diff covers:
- `git diff -- crates/gui/src/layout/mod.rs crates/gui/src/layout/patch.rs crates/gui/src/layout/engine/`, ignoring the three TAB-AFTER-REF hunks in mod.rs;
- `crates/gui/tests/lay_dirty.rs`, `overflow_measure.rs` and `typed_layout.rs`.

## IMPORTANT findings

Any of these is IMPORTANT:
- **Any step not equal to a cold rebuild:** geometry, overflow, baselines or the out-of-flow position. Watch especially reorder and edit in one pass, two edits to the same row in one settle, insert and remove next to a dirty slot, nested dirty parents, and an edit inside a positioned box whose static position also moved.
- **A stale index after a structural change or a panic** (classes 1 and 3).
- **Per-row work** that returns in another path, such as a style change on the parent, a flex `fill` sibling, grid, block CSS fallback, wrap, or a baseline-aligned row (class 13). Say which paths are allowed to be O(N) by design (a real geometry change to N rows) and whether the code keeps to that.
- **A cache that serves a stale answer** (class 9).
- **An overflow union** that keeps a removed edge or misses a new one.
- **A referee or generator that shares the live path** (class 11), or a generator that would not catch a stale-slot variant.

## Evidence

Every IMPORTANT finding needs:
- the code path (file:line);
- a check test, given in full;
- its run output, pasted.

To run a check, create ONE file, `crates/gui/tests/qa_laydirty_<tag>.rs` (Claude may use `repro_`). Run it plain and with GUI_COLD_CHECK=1, then DELETE it.

A finding with no run is at most PLAUSIBLE.

## Allowed runs

Plain and cold:
- `cargo test --locked -p gui --test lay_dirty --test typed_layout`
- `cargo test --locked -p gui --lib layout`

Also allowed:
- `cargo test --locked --release -p gui --test overflow_measure -- --ignored --nocapture --test-threads=1`

If the shared tree does not build because of another task's files, say so and review by reading.

## Output

Write `docs/m10/lay-dirty-r1-<tag>.md` (Claude: return the text) with:
- the verdict, PASS or FAIL;
- findings ranked important / plausible / nit / out-of-scope;
- the classes you probed;
- confirmation that your check file is deleted.

Be concise.
