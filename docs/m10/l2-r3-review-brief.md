Same rules as docs/m10/l2-review-brief.md (read its read-only, EVIDENCE, USER CODE, TEMPORARY CODE, CLASS and TINY NUMERIC sections; repro file crates/gui/tests/repro_<your-tag>.rs, deleted at the end). Another agent (K4GREEN) is editing engine.rs, app.rs, engine/turn.rs, reactive/scope.rs, component/control.rs, mailbox.rs, port.rs, clock.rs, environment.rs and focus.rs right now; build breaks there are not this round's.

Review L2 round 3: a review scoped to the round-3 change (D089). Earlier findings are already verified fixed. SCOPE: the counting rule and cache-key changes of L2 round 3 inside the typed layout engine:
- E1 Node::asked: a typed node's question is rewritten into its own limits (known width -> Exact, definite available width -> AtMost, max-content -> Unbounded, unknown height -> Unbounded) before cache lookup, cache store and counting. A width-alone question is answered by a both-sizes entry at the same width limit unless the node's width reads its height.
- E2: a typed node with no size, min or max of its own treats ContentSize and PerformLayout probes as one, and a height-only probe counts as both sizes. The min-content probe runs once per pass.
- The bridge gate (D084-D087, ADR-0027 "Amended" notes): a region root (typed node, CSS parent) may have at most 4 width groups (Unbounded plus three others), at most 1 width-alone and 1 both-sizes question per group, 1 min-content probe and 1 layout, each run once. A node below the root may have at most max(2, R+1) measures, R being everything its root ran. Strict nodes keep 2 measures and 1 layout.
- The width-reads-height flag of CSS containers is now exact: a single-line flex or grid reads a height only through an in-flow child that does, or through auto-repeated grid rows; a hidden node reads nothing; a typed node never reads available height.
- A child stretched across a fixed-width column keeps that width and is not asked again at the shared-out height.
- Pass counters are debug-only.
- The generator's CSS-ancestor filter is removed; it adds CSS flex rows/columns, one-auto-track grids and CSS chains.
Files: crates/gui/src/layout/engine/{cache.rs, mod.rs, typed.rs}, crates/gui/tests/typed_layout.rs, the one line in crates/gui/src/layout/tests.rs (nested flex asked 212->116, ran 52->32), ADR-0027 "As built (L2)", docs/research-2026-11-29-l2.md section 12, decisions D084-D088.

IMPORTANT means a real bug in that scope: a wrong box (any difference from the same tree built cold, or from Taffy/Chrome where the CSS path matched before), a stale cache answer after an edit, two questions folded into one key when their answers can differ, a CSS-path regression (flex()/grid/block trees now measured more often or laid out differently), a bound the gate fails to enforce (work that escapes the counter, a cap that can grow with depth or breadth), or counters/allocation leaking into release.

Look for:
- E1 key folding: can two inputs that map to the same typed limit give different answers? Example: AtMost(w) vs Exact(w) for a node with fill children, or an unknown height Unbounded vs MinContent for a node whose height depends on it. And the width-alone-from-both-sizes reuse when the width does read the height.
- E2: a node with its own min/max/size now excluded; check that the probe/layout merge cannot return a min-content answer for a layout question.
- The exact width-reads-height flag: multi-line flex (wrap), aspect ratio, percentage heights, a child that becomes visible, grid with fr rows, a nested typed child whose width reads height. Does each still re-measure when it must? Compare with a cold build and with chrome_layout/taffy_fixtures.
- The stretch change: stretched child with its own min/max height, align-self overriding stretch, wrap.
- Whether the bound can grow: the R+1 rule makes a descendant's allowance depend on its root, so check that a CSS chain under a typed row under a CSS chain does not compound.
- The tests prove their claims (red with the fix removed).
Name the failure classes in docs/failure-classes.md you probed.

You may run: cargo test -p gui --test typed_layout / typed_elements / chrome_layout / taffy_fixtures / flex_rows / flex_columns / flex_wrap / grid_rows / block / retained; cargo test -p gui --lib layout; plain and GUI_COLD_CHECK=1; release only for the generator.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope, each important with class, code path, repro code and repro output. Confirm the repro file is deleted. Be concise.
