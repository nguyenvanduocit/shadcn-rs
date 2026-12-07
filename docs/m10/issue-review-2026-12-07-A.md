# Issue re-verification 2026-12-07, slice A (rows 2-272, open only)

Read-only check of 90 open rows against HEAD e6e0f962. No cargo was run. A row marked UNSURE names the one filtered
command that settles it.

## Summary

| verdict | count | rows |
|---|---|---|
| FIXED | 8 | 2, 145, 155, 173, 210, 212, 219, 224 |
| OBSOLETE | 0 | (examples/app is deleted by b4bf7b87, so the paths cited in 251-260 are gone, but each API gap still exists; kept STILL-OPEN) |
| DUPLICATE | 7 | 32 (dup of 94), 87 and 93 (of 101), 124 and 250 (of 83), 127 (of 126), 146 (of 179) |
| UNSURE | 8 | 34, 55, 86, 99, 164, 223, 259, 269 |
| STILL-OPEN | 67 | the rest |

Improve, for STILL-OPEN and UNSURE (75): QUICK 16, MEDIUM 14, DESIGN 8, PARK 37.

### Top 10 improvement candidates (value toward the release or engine debt, against cost)

1. **86**: run the ignored class-8 identity test. If it is red, this is a real identity loss (a layer with an exit and an `each`, beside a range, moved by an insert). K8 removed the "legacy render around run-once" doubt, so this belongs to the engine lane. The test costs one run; a fix is MEDIUM.
2. **270**: audit the 19 `dynamic_view` sites in shadcn/primitives (unchanged since filing). Where only a value changes, use a binding instead (invariant: no remount that loses state; add a MEASURE row each). Port lane, MEDIUM.
3. **271**: send the select/command option list through the list window. Mounting costs 4n+5 bindings, and open/close allocate about 30/14 per option (invariant: no per-row work in a long list). MEDIUM.
4. **73 + 83 (+124, 250 dups)**: ENGINE-COMMIT is no longer blocked. The "uncommitted app.rs/compositor/gpu edits" were committed (9384ee67, d9ab44c5; `git status crates/gui/src` is clean). Start the task. MEDIUM.
5. **176 (with 249)**: frame entries are addressed by dense paint-order index, so any structural insert rewrites every later sibling (class 13). 249's structural-append allocation that grows with n is probably the same root. This needs an architect design: entries addressed by stable slot. DESIGN.
6. **148**: the scroll range counts only direct children's margin boxes (layout/place.rs:356-364). ADR-0042 has landed (1b473264), so the planned fix is unblocked: read the node's own `scrollable_overflow_rect`. This is a correctness gap against Chrome in ScrollArea. MEDIUM.
7. **39**: add the `std::net::{TcpStream::connect, UdpSocket::bind, TcpListener::bind}` and `std::env::{set_var, remove_var}` bans to crates/primitives/clippy.toml and crates/shadcn/clippy.toml (and chatcn). `the_clippy_bans_are_kept` keeps the files equal. QUICK.
8. **188**: layout/write.rs:313 makes a new `VecDeque<LayerTodo>` every layout pass, which costs 256 B per steady frame with a deferred surface. Keep a spare on `LayoutTree`, as `spare_homes` does. QUICK.
9. **94 (+32)**: the bigtable scene still uses a fixed `wait 3000` (stress/scenes.rs:121-131). Gate its steady window on the background sort/filter result so steady allocations are deterministic. QUICK.
10. **203**: the tabs trigger's light inactive text should be `foreground/60`. The reverted fix cost +2 bindings per tab change. The flip is now O(1), since the Selector (D225/D226) exists. Ask the perf lead for the +2 exception, or add a multi-field binding. QUICK with the exception.

Other cheap wins: 272 (ADR-0026 status line, doc only), 267 (typed `Div::restyle`), 196 (item_group gap by size), 177/205/199 (generator NITs, test-only), 100 (seal `NodeStyle::plan_jobs`).

## Table

| row | owner | class | verdict | improve | evidence | proposed action |
|---|---|---|---|---|---|---|
| 2 | S14R | systemic | FIXED | - | kept_closures.rs:190 (impl-only bounds, "CLIP's lint gaps"), :215-216 (Callback in a signal), :223-260 (call-method traits, AppHandle); K4g 7067ef01 | `resolve 2 fixed "kept_closures lint covers impl bounds, Callback in signals, AppHandle and call-method traits (K4g 7067ef01)"` |
| 5 | V6 | minor | STILL-OPEN | PARK | measurement/logging leftovers; V6 parked (D104) | keep |
| 6 | P12 | architectural | STILL-OPEN | DESIGN | no f64/rebased coordinates in list/virtual_list/windowed.rs; P12 parked; overlaps 28 | keep (P12) |
| 28 | K5 | architectural | STILL-OPEN | DESIGN | windowed.rs:330 still a flex column; no origin rebase | keep (K5/P12) |
| 31 | POST-RELEASE | minor | STILL-OPEN | PARK | patch.rs:923-933 step 1 writes `was_disabled` from fixed attrs on first mount, then :958-959 rewrites | keep |
| 32 | POST-RELEASE | minor | DUPLICATE | - | same cause as 94 (off-thread sort/filter lands in steady window) | `resolve 32 superseded "dup of 94"` |
| 33 | POST-RELEASE | long-term | STILL-OPEN | PARK | list/view.rs:377 `std::thread::spawn`; D083 admission blocker unchanged | keep |
| 34 | POST-RELEASE | long-term | UNSURE | PARK | no change targeted it; settle: rerun the 50-wheel-step heap scenario on virtual_each and print `heap::now().live` per round | keep |
| 35 | POST-RELEASE | minor | STILL-OPEN | PARK | by design (occurrence keying, ADR-0026); debug report exists | keep |
| 38 | V12 | minor | STILL-OPEN | MEDIUM | port.rs:138, mailbox.rs:516 `on_release` with no take-back (reactive/effect.rs:146) | keep (V12) |
| 39 | S14R | minor | STILL-OPEN | QUICK | no `net::`/`set_var` in primitives/shadcn/chatcn clippy.toml | task: add std::net and env::set_var/remove_var bans to the three clippy.toml |
| 41 | S14R | minor | STILL-OPEN | PARK | component_lints.rs:57-58 documents it as a deliberate miss | keep, or resolve as accepted limit |
| 54 | K5 | minor | STILL-OPEN | PARK | patch.rs:1726 `homes.old.get(i)` by declared index; result correct (D046) | keep (K5) |
| 55 | POST-RELEASE | long-term | UNSURE | QUICK | peer.rs:671-677 doc still says "grows with log n"; settle: print `resolve` of `hide_reveal_allocations(10/1000)` in layout::tests::peer; if it grows, reserve the item Vec | keep |
| 61 | RTRACE | systemic | STILL-OPEN | DESIGN | app.rs:1291 `reactive::take_trace()` thread-wide | keep (RTRACE) |
| 73 | ENGINE-COMMIT | architectural | STILL-OPEN | MEDIUM | research-2026-12-05-engine-cost.md:17,122; blocker gone (gui src clean after 9384ee67/d9ab44c5) | start ENGINE-COMMIT |
| 74 | S9 | architectural | STILL-OPEN | DESIGN | style.rs:131-139 one radius per corner; decoration.rs:580 test still `#[ignore]` | keep (architect: per-axis radii) |
| 78 | L2F | architectural | STILL-OPEN | MEDIUM | style.rs:1937-1969 still holds flex_grow/align_self/grid_row | keep (L2F) |
| 83 | ENGINE-COMMIT | architectural | STILL-OPEN | MEDIUM | same as 73 (still pages); keep as umbrella for 124/250 | start ENGINE-COMMIT |
| 86 | K5 | architectural | UNSURE | MEDIUM | layout/referee/tests.rs:768-771 still `#[ignore]` known red; settle: `cargo test -p gui --lib an_each_in_a_layer_moved_on_by_an_insert_before_it_keeps_its_rows -- --ignored` | run it; if red, an engine-lane task (identity, class 8) |
| 87 | L2F | minor | DUPLICATE | - | its own re-home note says "replaced by the L2F future-target issue" (101) | `resolve 87 superseded "dup of 101"` |
| 91 | L2F | minor | STILL-OPEN | PARK | engine/mod.rs:1223 width_reads_height unchanged | keep (L2F) |
| 92 | L2F | minor | STILL-OPEN | PARK | hot-path cache precision; needs perf budget | keep (L2F) |
| 93 | L2F | long-term | DUPLICATE | - | note says replaced by 101 (G2 gate) | `resolve 93 superseded "dup of 101"` |
| 94 | POST-RELEASE | minor | STILL-OPEN | QUICK | stress/scenes.rs:121-131 fixed `wait 3000`, no wait on the background result | task: bigtable steady window waits for the sort/filter result (absorbs 32) |
| 95 | L2F | systemic | STILL-OPEN | PARK | report-only per D105; no commit targeted stack.rs batching | keep (L2F, part of 101) |
| 96 | L2F | minor | STILL-OPEN | PARK | cache.rs:336-376 record keys vs :408 finite_heights merge, unchanged | keep (L2F) |
| 97 | L2F | minor | STILL-OPEN | PARK | constant per node; report-only (D105) | keep (L2F) |
| 98 | L2F | minor | STILL-OPEN | PARK | constant per node; report-only (D105) | keep (L2F) |
| 99 | L2F | minor | UNSURE | PARK | PLAUSIBLE, no repro; settle: grid scaling test asserting computed == asked with a cell `place()` returns None | keep |
| 100 | L2F | minor | STILL-OPEN | QUICK | engine/mod.rs:78,121,142 `pub trait NodeStyle` / `fn plan_jobs` / `pub struct PlanChunk` | task: seal plan_jobs with a crate-private token (updates API snapshot) |
| 101 | L2F | long-term | STILL-OPEN | PARK | L2F parked; umbrella for 87/93/95-98 | keep |
| 105 | POST-RELEASE | minor | STILL-OPEN | DESIGN | primitives/select.rs:83-85 "closing plays no exit animation"; no `Div::awake` | keep |
| 117 | POST-RELEASE | architectural | STILL-OPEN | PARK | D114 budget recorded not gated | keep |
| 118 | POST-RELEASE | architectural | STILL-OPEN | QUICK | component.rs:553-558 `short_name` still trims to last segment; the shared-mount blocker is gone (K8) | task: carry full `type_name` into the field incident signature |
| 124 | ENGINE-COMMIT | long-term | DUPLICATE | - | text says "fold into issue 83" | `resolve 124 superseded "dup of 83"` |
| 125 | K4f | long-term | STILL-OPEN | PARK | chunk/timing.rs:94-117 lease unchanged; silent untimed | keep |
| 126 | POST-RELEASE | architectural | STILL-OPEN | PARK | ADR-0041 proposed, not built | keep |
| 127 | POST-RELEASE | architectural | DUPLICATE | - | open questions of 126 ("goes with 126") | `resolve 127 superseded "dup of 126 (fold questions into it)"` |
| 130 | POST-RELEASE | minor | STILL-OPEN | PARK | documented in docs/field.md | keep |
| 138 | architect | architectural | STILL-OPEN | DESIGN | holder.rs:876-893 / engine.rs:1649 `map_apart` drains HashMaps | keep (architect) |
| 145 | POST-RELEASE | long-term | FIXED | - | 1b473264 LAY-OVERFLOW (ADR-0042, D124): relayout no longer sets `outer` on overflow change (engine/mod.rs:1821-1837); D128 budget 4/2 constant | `resolve 145 fixed "LAY-OVERFLOW 1b473264: overflow is not a layout answer"` |
| 146 | POST-RELEASE | long-term | DUPLICATE | - | 179 "extends issue 146" with later data | `resolve 146 superseded "dup of 179"` |
| 147 | POST-RELEASE | minor | STILL-OPEN | PARK | compositor/replay.rs:1653 `mail_logged(at, 5 s)` | keep |
| 148 | POST-RELEASE | long-term | STILL-OPEN | MEDIUM | layout/place.rs:356-364 direct children only; ADR-0042 landed, so unblocked | task: scroll range from the node's scrollable_overflow_rect (engine lane, layout) |
| 155 | POST-RELEASE | minor | FIXED | - | `score.scan()` finds 0 legacy sites at HEAD (K8 e6930963 deleted the mechanisms) | `resolve 155 fixed "score.py legacy count is 0 at HEAD"` |
| 164 | POST-RELEASE | minor | UNSURE | PARK | load-dependent; settle: `cargo test -p gui --test field_incidents` 5x under load > CPU count | keep |
| 172 | S9 | long-term | STILL-OPEN | MEDIUM | no scrollbar-gutter in gui; message_scroller.rs hides the bar | keep (S9) |
| 173 | S9 | minor | FIXED | - | verdict/baseline/vega.tsv QuestionnaireShortcutsDemo 100.0 (was 0) | `resolve 173 fixed "vega baseline 100.0"` |
| 174 | S9 | minor | STILL-OPEN | MEDIUM | shadcn/src/field.rs has no disabled state; FieldGroupDemo 96.2 | keep (port lane) |
| 176 | architect | architectural | STILL-OPEN | DESIGN | dense paint-order frame index unchanged; no slot-addressed frame commit | architect design; link with 249 |
| 177 | POST-RELEASE | minor | STILL-OPEN | QUICK | presence_exit.rs:256-316 every node listens, no mount log | task: random listener subset + mount log in check_edits |
| 179 | POST-RELEASE | long-term | STILL-OPEN | PARK | bench recorded not gated (D114) | keep (absorbs 146) |
| 187 | S9 | minor | STILL-OPEN | MEDIUM | layout/field.rs:134 centring unchanged; cause unsettled (probe needed); 38 demos | task: engine-lane probe (bounds dump vs Chrome inner editor) |
| 188 | POST-RELEASE | minor | STILL-OPEN | QUICK | layout/write.rs:313 new VecDeque per pass | task: retain LayerTodo scratch on LayoutTree |
| 189 | POST-RELEASE | long-term | STILL-OPEN | PARK | grid track sizing reuse not built | keep |
| 194 | POST-RELEASE | minor | STILL-OPEN | PARK | optional, within D128 | keep |
| 196 | S9 | minor | STILL-OPEN | QUICK | item.rs:325-331 `gap(16.0)` fixed | task: item_group gap by item size (10/8 for sm/xs) |
| 199 | POST-RELEASE | minor | STILL-OPEN | QUICK | text_input_mode.rs:394 fixed table referee | keep (generator NIT) |
| 203 | S9 | minor | STILL-OPEN | QUICK | tabs.rs:391-397 light branch Foreground; Selector (D226) makes the flip 2 rows | task: foreground/60 with perf-lead +2 exception |
| 204 | POST-RELEASE | minor | STILL-OPEN | PARK | patch.rs:1527-1531 inline projection clears `layer_read` | keep |
| 205 | POST-RELEASE | minor | STILL-OPEN | QUICK | bind_count.rs covers input + layer only | task: add position/tab_after/InFlow move to generator |
| 210 | S9E | minor | FIXED | - | verdict/main.ts:369 snapshots carousel before first autoplay; timers/rAF frozen (main.ts:134-216); reference now React (D185) | `resolve 210 fixed "S9E harness freezes autoplay; D185 reference"` |
| 212 | S9 | minor | FIXED | - | harness changes committed: main.ts:181-238, run.sh:105-114 VERDICT_PORT check | `resolve 212 fixed "harness committed"` |
| 215 | S9 | minor | STILL-OPEN | PARK | shoot.mjs:54 keeps GPU raster; owner decision on CPU rebase | keep (owner) |
| 219 | S9E | systemic | FIXED | - | baseline/vega.tsv AttachmentDemo 99.9 matches measured (D185 rebase) | `resolve 219 fixed "baseline pinned at 99.9"` |
| 223 | CHECK-GREEN | minor | UNSURE | QUICK | allowlist entry added after filing: component_lints.rs:112 (5cad11f8, per D148(3)); D241 still lists it; settle: `cargo test -p gui --test component_lints no_signal_holds_a_cell` | run; resolve fixed if green |
| 224 | architect | architectural | FIXED | - | D148(2); GALLERY 2d988225: page renders once in setup (docs/docs/mod.rs:730-747) | `resolve 224 fixed "D148 run-once page contract, 2d988225"` |
| 245 | POST-RELEASE | minor | STILL-OPEN | PARK | filed after 787d97ec frame cut; recursive patch remains | keep |
| 249 | ENGINE-COMMIT | minor | STILL-OPEN | MEDIUM | research note line 15: append O(n) record/tables; likely same root as 176 | keep (needs paint design) |
| 250 | ENGINE-COMMIT | minor | DUPLICATE | - | release-bench numbers for 83's caps | `resolve 250 superseded "dup of 83"` |
| 251 | POST-RELEASE | minor | STILL-OPEN | QUICK | select.rs:164 hard `named("select-trigger")`; examples/app deleted (b4bf7b87) | keep; refresh evidence path |
| 252 | POST-RELEASE | minor | STILL-OPEN | PARK | app.rs:3297 click_text needs on-screen text; app path gone | keep |
| 253 | POST-RELEASE | architectural | STILL-OPEN | PARK | no table background-view adapter | keep |
| 254 | POST-RELEASE | minor | STILL-OPEN | PARK | only `Modifiers::primary()` helper (events.rs:35) | keep |
| 255 | POST-RELEASE | minor | STILL-OPEN | PARK | breadcrumb.rs:18-20 id + `.child(label)` pattern persists | keep |
| 256 | POST-RELEASE | minor | STILL-OPEN | PARK | dialog.rs:21-32 ModalTitle | keep |
| 257 | POST-RELEASE | minor | STILL-OPEN | PARK | Scenario has no FieldConfig entry | keep |
| 258 | POST-RELEASE | architectural | STILL-OPEN | PARK | no chart viewport | keep |
| 259 | POST-RELEASE | minor | UNSURE | PARK | rule at layout/write.rs:701; settle: docs scenario opening grouped command list and asserting no access fault | keep |
| 260 | POST-RELEASE | minor | STILL-OPEN | PARK | native_select.rs:1-5 no OS popup by design | keep or resolve as by-design |
| 261 | POST-RELEASE | long-term | STILL-OPEN | PARK | verdict/common.css:11-18 only Inter and Geist Mono | keep |
| 262 | POST-RELEASE | long-term | STILL-OPEN | MEDIUM | no component reads Menu.inverted/translucent (only theme/spec.rs) | keep |
| 263 | POST-RELEASE | long-term | STILL-OPEN | MEDIUM | dialog.rs:537 Icon::X, accordion.rs:169, navigation_menu.rs:260 Icon::ChevronDown; no IconRole use outside icons/ | keep |
| 267 | POST-RELEASE | minor | STILL-OPEN | QUICK | base_parts.rs:23-28 Div->Element->restyle->Div round trip | task: typed Div::restyle |
| 268 | POST-RELEASE | architectural | STILL-OPEN | DESIGN | no destination-aware surface composition | keep |
| 269 | POST-RELEASE | minor | UNSURE | QUICK | motion.rs:2075 model clamps only `max(0.0)`; test runs 32 seeds by default (includes 5); settle: `SEED=5 ITERATIONS=1 cargo test -p gui --lib same_clock_seeded_retargets_leave_only_future_runs` | if red: clamp model alpha to [0,1] |
| 270 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | still 19 `dynamic_view(` in shadcn/primitives src (same list) | task: port-lane dynamic_view audit with MEASURE rows |
| 271 | POST-RELEASE | architectural | STILL-OPEN | MEDIUM | bindings half fixed (b0dafeba, D226); options still not windowed | task: window select/command options |
| 272 | POST-RELEASE | minor | STILL-OPEN | QUICK | docs/adr/0026:3-4 still "K4f, the slice, K5-K8 not yet built"; ADR-0013 status already updated | task: update ADR-0026 status/As built |
