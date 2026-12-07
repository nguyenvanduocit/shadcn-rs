# Handoff: ENGINE-COMMIT round 2 (engine lane, cap 3)

Round-1 engineer (Claude subagent) finished the work but is out of usage; its edits are in the working tree (gpu/, compositor/mod.rs, chunk/, layout/{mod,patch,write}.rs, motion.rs, paint.rs, tests/engine_cost.rs, tests/layers_alloc.rs). Do not discard them. Review brief of r1: docs/m10/review-brief-engine-commit-r1.md (read it for the claims and scope).

## r1 review result (Codex, FAIL)
IMPORTANT, systemic: a steady animated frame with a ROTATING BORDERED shape still allocates every frame. Measured in release: 2,660 engine-owned allocations over 300 warm frames with a 2 px border on a rotating spinner, versus 4 with a zero-width border (budget 8). Code path: crates/gui/src/gpu/frame.rs ~2686-2700: `Item::Band` (and likely `Item::Superellipse` right after it) builds its path with `Path::band(..).build()` / `Path::superellipse_band(..)` every frame, while `Item::Rect` / `Item::RoundedRect` go through the `shape_path(key, ..)` cache. Under a transform (matrix draw path) the band is rebuilt each frame.
Issue 638 (wgpu "texture used as RESOURCE and COLOR_TARGET") was re-run by the reviewer and PASSES now. Issue 577's failure is a test-fixture clock bug, already fixed by the orchestrator in window.rs (not yours).

## Fix (decision)
Root cause: band-like items bypass the shape cache. Every path an `Item` builds in the GPU frame goes through the same `shape_path` cache, keyed by the item's geometry in its own (pre-transform) space, so a transform change never rebuilds it. Apply to Band, Superellipse and any other per-frame `Path::...build()` in that match. Check the cache key includes everything the path depends on (bounds, both radii, k, scale) so a real change still rebuilds.

## To do
1. First add the regression test to crates/gui/tests/engine_cost.rs: a steady animated frame with a rotating spinner that has a 2 px border commits at most the same budget as the borderless one (≤8 own allocations over 300 frames). Show it red on the current tree.
2. Fix as decided; show it green. Prove the cache key: a test where the border width or radius changes mid-animation still draws the new geometry (pixel or path-count check), red if the key omits that field (targeted revert of your own lines).
3. Re-run the r1 tests: a_steady_animated_frame_commits_nothing_of_its_own, a_still_frame_commits_nothing, an_append_records_and_commits_a_count_independent_of_the_rows, reused_frame_buffers_never_show_a_previous_frames_entry, layers_alloc a_steady_frame_with_a_deferred_surface_allocates_nothing — release where the test requires it, plus GUI_COLD_CHECK=1 for the debug ones.
4. `tools/check.sh <your claimed paths>` (list failures that are only in other tasks' files: GUI-A11Y-SET access/*, element.rs, docs/api snapshots).
5. Do NOT commit; report: change, tests (red-before yes/no), numbers before/after, commands with output.

## Rules
AGENTS.md Principles; edit only with your file-edit tool; no stash/restore/reset/clean/branch/worktree; no /tmp; no hand-set target dir. Prefix every cargo/check command with `SHADCN_RS_AGENT=ENGINE-COMMIT`. Other agents: GUI-A11Y-SET (element.rs, access*, shadcn button.rs, chatcn), VERDICT-PARITY (shadcn chart.rs, verdict). Never a full suite.
