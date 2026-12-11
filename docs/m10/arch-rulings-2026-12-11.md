# Architect rulings for the issue burn, 2026-12-11

These rulings answer section 2 of `docs/m10/issue-burn-2026-12-11.md`. Each one is a row in `docs/decisions.tsv`,
and that row is the canonical text. Handoffs and review briefs cite the Dnnn.

## Outcomes

| Issue | Decision | Outcome |
|---|---|---|
| 61 | D349 | task RTRACE-OWNER |
| 74 | D350 | task ELLIPTICAL-INNER-CORNERS |
| 126 | D351 | ADR-0041 accepted with amendments; task COLD-REMOUNT |
| 290 | D352 | task TABLE-LAYOUT |
| 363 | D353 | task LIST-CONTENT-INSET |
| 473, 474, 475 (+798) | D354 | tasks API-BIND-FORWARD, API-PARTS, API-TEXT-LAY (performance-dx-lead co-signs the api-dx half) |
| 797 | D355 | task TOKEN-NO-STYLE-CHECK (clippy option a) |
| 253 | D356 | task TABLE-VIEW (no new adapter; glue over `gui::list::Views`) |
| 258 | D357 | task CHART-VIEWPORT |
| 696 | D358 | closed (superseded by the D256/D257 bound) |
| 960 | D359 | closed (O(window), the ADR-0046 D268 trigger stands) |
| 774 | D360 | task BACKDROP-ROOTS |
| 832 | D361 | task VIEWPORT-ESTIMATE |
| 661 | D362 | task GLIDE-ROW |
| 972 | D363 | waits on BUILD-BENCH (go only if P0 shows the saving) |
| 973 | D363 | Forge kept for the dependency store; the D236 note waits for BUILD-SPEED to be unparked |
| 974 | D363 | waits on BUILD-BENCH after B1-B6; try `-Z threads` before any split |
| 631 | D364 | serialisation folded into BUILD-GATE (971); CHATCN-SPLIT when chatcn resumes |
| 919, 601 | D365 | task DOC-RULES |

## New tasks, in order

Sizes follow the triage: S is about 1.5 h, M about 3 h, L about 6 h, review included. One writer at a time (D340).

| # | Task | Lane | Issues | Main paths | Size | Acceptance check |
|---|---|---|---|---|---|---|
| 1 | DOC-RULES | docs | 919, 601 (+ ADR-0026 line for 696) | `docs/adr/0019-*`, `docs/adr/0014-*`, `docs/adr/0026-*`, `docs/failure-classes.md` | S | ADR-0019/0014 state the Measure rule. Class 46 is listed with its question and test. ADR-0026's tall-row line cites D358 |
| 2 | TOKEN-NO-STYLE-CHECK | port | 797 | `crates/primitives/clippy.toml`, `crates/gui/tests/component_lints.rs` | S | a poc calling `.background()` in primitives fails clippy; the lint test accepts a primitives superset |
| 3 | VIEWPORT-ESTIMATE | engine (list window) | 832 | `crates/gui/src/list/virtual_list.rs` | S | at 240 px with `fit_rows`, the first window is within the budget computed from the viewport (the D305 harness); setups on Select open fall in its measure |
| 4 | RTRACE-OWNER | engine (reactive) | 61 | `crates/gui/src/reactive/{runtime,trace}.rs`, `focus.rs`, `app.rs` | M | in a two-window scenario, each window's `report.reactive.writes` holds only the writes of its own turns, and no-window writes appear in neither (failure class 16 test, red first) |
| 5 | LIST-CONTENT-INSET | engine (list window) | 363 | `crates/gui/src/list/virtual_list*`, `crates/shadcn/src/message_scroller.rs` | M | the list-window generator runs random insets against a cold rebuild; MessageScroller verdict is not worse |
| 6 | TABLE-VIEW | port | 253 | `crates/shadcn/src/table.rs`, `crates/shadcn/tests/flow_table_view.rs` | S | a flow sorts and filters 1M rows through Views, plain and cold; the measure shows 0 UI-thread sort work |
| 7 | API-TEXT-LAY | engine (API) | 475 | `crates/gui/src/element.rs`, `layout/lay.rs`, `tools/score.py`, callers | S | `text` takes `IntoValue<String, M>`, `text_bound` is gone, a fixed text makes no binding (measure); `Lay::hug_all`; a ratchet on `Display::Flex` sites in shadcn |
| 8 | API-BIND-FORWARD | port | 474, 798 | `crates/shadcn/src/*`, chatcn callers | L | one positional `Bind` per value control; one forwarding trait; no `forward!` and no `.class(\|d\|)`; the workspace compiles; scenarios plain and cold |
| 9 | API-PARTS | port | 473 | `crates/shadcn/src/*`, `part.rs`, chatcn callers | L | one `x(args, \|cx\| parts)` shape; no `.finish`, `.build` or `.into_div`; verdict is not worse |
| 10 | COLD-REMOUNT | engine (reactive + structure) | 126 | `crates/gui/src/component.rs`, `component/once.rs`, `reactive/`, `engine` | L | the ADR-0041 amendments: broken variants (theme capture, get_untracked) fail cold and pass today; the perf-dx-lead budget holds |
| 11 | TABLE-LAYOUT | engine (layout) | 290 | `crates/gui/src/layout/engine/`, `crates/shadcn/src/table.rs`, ADR-0027 section | L | the layout generator covers colspan and auto columns against a cold rebuild; Maia TableDemo and DataTableDemo verdict rise |
| 12 | BACKDROP-ROOTS | engine (paint) | 774 | `crates/gui/src/gpu/{read,frame}.rs` | M | opacity-only and transform-only wrapper fixtures match a spec-rule reference; a broken variant (physical root) is caught |
| 13 | GLIDE-ROW | engine (list + scroll) | 661 | `crates/gui/src/list/virtual_list.rs`, `scroll.rs`, `compositor/scroll.rs` | M | the scroll generator interleaves row glides with row measurements; it lands on the row within 1 device px; there is no velocity jump on retarget; reduced motion jumps |
| 14 | CHART-VIEWPORT | engine + port | 258 | `crates/primitives/src/viewport.rs`, `crates/shadcn/src/chart.rs` | L | wheel zoom anchored at the pointer, drag pan and clamping are covered by scenario tests; there is no per-point UI work over a 1M-sample series (measure) |
| 15 | ELLIPTICAL-INNER-CORNERS | engine (paint) | 74 | `crates/gui/src/paint.rs`, `gpu/` shaders | L | `unequal_borders_inset_each_corner_axis_on_its_own` is un-ignored and green; equal borders keep the circular fast path (DRAW-BATCH-MEASURE is not worse) |

Waiting, not in the queue:
- **BUILD-SELF-DEVDEP (972)** waits on BUILD-BENCH.
- **BUILD-FORGE-NOTE (973)** is a D236 note plus the wasted-attempt check inside BUILD-BENCH.
- **BUILD-GUI-SPLIT (974)** waits on BUILD-BENCH after B1-B6.
- **CHATCN-SPLIT (631)** waits on the user resuming chatcn.

## Ordering

Tasks 1-3 are small and unblock checks. Tasks 4-6 close systemic and long-list contracts. The API tasks (7-9)
run before chatcn resumes, so chatcn callers move once, not twice. Tasks 10-15 are the large engine contracts,
ordered by how much they protect correctness (cold referee) before verdict gains (table) and rarer visuals (backdrop
chains, elliptical corners).
