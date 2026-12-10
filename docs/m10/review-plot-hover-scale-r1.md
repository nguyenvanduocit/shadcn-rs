You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn). You review the uncommitted working tree. Read AGENTS.md first.

READ-ONLY, except repro tests.
- You may add a temporary repro only as a new file `crates/gui/tests/poc_phs_<you>.rs` (<you> = codex or claude). Remove it when done.
- Do not edit any other file. Another engineer is editing crates/gui/src/app.rs and profile/wire right now, and gpu/batch.rs, frame.rs and scene.rs are under another review; ignore those diffs.
- No git writes.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-PHS-<you>.
- No /tmp. No full suites.

EVIDENCE. Every IMPORTANT finding needs:
1. the code path (file:line);
2. a repro test, in full;
3. its run output, pasted.
Without a run repro, a finding is at most PLAUSIBLE.

SCOPE. Task PLOT-HOVER-SCALE (engine lane, class 26: window-to-local mapping under a scaled ancestor). Prior design: decision D149 in docs/decisions.tsv (a resting pointer has one judgement, made over the presented frame).

Files: crates/gui/src/chunk/plot.rs, crates/gui/src/chunk/series.rs, crates/gui/src/interact.rs, crates/gui/src/canvas/tests.rs. The engineer's full notes, with test names and peer citations, are in docs/m10/plot-hover-scale-handoff.md. Read them.

Issues (docs/issues.tsv; issue N is line N+1):
- **945:** a plot under a non-uniform scale could miss a dot inside the window reach.
  - Fix: `PlotPicture::hit` searches the reach's widest local extent and ranks by window distance through a map, via `Reach { window, local, map }` and `SeriesSnapshot::nearest_seen`.
  - `plot_reach` replaces the two-query fallback.
  - Red was shown by restoring the old logic. There is a seeded referee of 200 maps over 20k points against a plain scan, and it also proves the old answer differs.
- **920:** already fixed on HEAD; the test is now un-ignored.
- **931:** the claim is that this is not a bug. Drag and wheel `x/y` already come through `Shown::to_node`. Three repros are added and are green: drag under scale 0.5, drag under rotate 90, wheel under scale 0.5. The drag repros go red with the raw window position.

Look for:
- **945 correctness.** Can the widest-extent search radius miss a dot whose window distance is within reach, under skew-like maps (rotation combined with non-uniform scale) or a flip? Is the pyramid walk's pruning still valid when ranking by window length?
- **Degenerate maps.** Scale 0, or a near-singular map. `plot_reach` returns None: is the hover then cleared, not stale?
- **The hover cache.** It keys on `Reach` with PartialEq on floats. Could NaN make it never equal, so the query reruns every frame (class 13)? Could it be equal when it should not be?
- **931.** Is the "not a bug" claim true for every path: drag start, move, end, cancel, wheel, and a nested canvas inside a scrolled and scaled parent? The wheel repro cannot fail on the raw position. Is there a wheel case that could?
- **Referee independence (class 11).** Does the series referee share the code it judges?
- **Performance.** Does the wider search radius add per-move cost on a million-point plot? Hover must stay O(log n + k).

You may run the filtered tests named in the handoff, plain and with GUI_COLD_CHECK=1, and your repro.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding needs its class, code path, repro code and repro output. Confirm the repro is removed. Be concise. Write the report to docs/m10/review-plot-hover-scale-r1-<you>.md if you can write files.
