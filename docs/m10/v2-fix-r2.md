# V2 fix round 2 (Codex Astra FAIL 2, Opus FAIL 1). Base 1c176f5. Rules: /tmp/m10/rules.md. One more review round may follow; make this one complete.

Both reviewers trace the same root cause from two sides: the focus path used in a pass can differ from where the walk actually finds the focused node (a focused field moved A→B in one render; an unkeyed sibling inserted before an ancestor shifts Index paths), and nothing reconciles the two.

Decision — one rule, owned in one place:
1. **`resolve` reads `focus_at` (decided before descent, same for live and cold); the walk records where the focused node actually is (discovered path + layer); `place` uses the discovered path** (Opus 1: restores same-pass correctness for scroll children/virtual-list pinning; a cold build walks before placing too, so parity holds).
2. **A discovered path/layer different from the `focus_at` the pass used is a reason to run another pass**, decided in the same place that decides whether layout has settled (Codex 1). `focus_at` is updated to the discovered value, so the next pass's `resolve` flags match, and the presented frame never shows the stale highlight. If passes run out (LAYOUT_PASSES), the next frame is scheduled (as today) and live/cold still agree.
3. **Placement's cache depends on the focused path** (Codex 2): scroll containers on the old and the new focused path are invalidated when it changes, so a scroll handle never keeps reporting the old row.
4. Nits: `sync_focus` before a pass only when `drop_lost` changed focus (Opus nit; no O(n) scan per pass); `GUI_COLD_CHECK` means on only for a true value ("1"/"true"), the same rule in app.rs and the stress `--cold` check (Opus out-of-scope, trivial, take it).

Tests (each fails without its fix, targeted revert with Edit):
- focused field moved from container A to B in one render, each container's background from focus_within: the FIRST frame after the move shows B highlighted, A not (live and cold);
- same handle moved from keyed row A to keyed row B inside a scroll container: the scroll handle reports B;
- a virtual list whose focused row is pinned out of the window, with an unkeyed sibling inserted before an ancestor in the same frame: the row stays built and focused.

Other agents now: list/* + layout/engine/cache.rs + sum_tree.rs (M15 list fixes — virtual_list.rs is theirs: if you need a change there, keep it minimal and re-read first), gui-display + clock/window/thread.rs (D1), shadcn drawer/holder/toast + primitives date (K4a lint sites). Checks: fmt own files, clippy -p gui -p shadcn -p primitives --all-targets -D warnings, cargo test -p gui -p shadcn -p primitives, GUI_COLD_CHECK=1 cargo test -p gui -p shadcn, bench.sh 0 SLOWER, stress --run threads. Report briefly.
