# TOAST-ALLOC

## Round 1

**Round 1 measured 2,611 UI-thread allocations.** The release stress
assertion against the long-term 2,150 target failed at 2,641 before the
changes and at 2,611 afterward. The coordinator set the interim ceiling
to measured + about 1.5%, lowering it from 2,678 to 2,650. D156's target
remains 2,150, a gap of 461 allocations. D160 assigns the engine-owned
per-window speech queue to ANNOUNCE. Round 2 will port the toaster onto
that queue and repeat this workload.

The interim ceiling leaves 39 allocations of headroom. The former 2,641
measurement would still pass it. The direct before/after measurement
establishes the round-one saving.

Burst 30 on the retained pre-port release binary measured 2,132 UI-thread
allocations (K8 report, accepted baseline). On December 1 the current release
binary measured 2,641 at a one-minute load of 3.01 on 10 CPUs. The gap is 509
allocations, of which 491 must be recovered to reach 2,150.

## Measurement boundaries

The stress counter sums `FrameReport.footprint.thread` over frames drawn by
the click. Action-scoped DHAT includes command dispatch, formatting the
returned frame report and work on other threads. Run the DHAT build with
`STRESS_DHAT_ACTION='click "Burst 30"'` in an empty output directory below
`target`. Use an ordinary release build for the ceiling.

| Release measurement | Before | After |
| --- | ---: | ---: |
| UI-thread allocations within the frames | 2,641 | 2,611 |
| All-thread allocations across the click command (DHAT) | 3,083 | 2,883 |
| All-thread bytes allocated across the click command | 1,678,559 | 1,676,296 |
| One-minute load before UI run, 10 logical CPUs | 8.29 | 8.02 |
| One-minute load before DHAT run | 8.02 | 7.70 |

The ordinary release counter recovered 30 allocations. Across the wider
command, DHAT recovered 200. `Headless::commit` draws inline, before the
pipeline samples the thread counter. Renderer work can therefore contribute
to that counter. Formatting the returned report happens after the sample.

| Site or operation | R1 before | R1 after |
| --- | ---: | ---: |
| Signal name formatting | 89 | 0 |
| Formatting node IDs in the layout report | 49 | 1 |
| XML document parse for built-in icons | 45 | 45 |
| Taffy grid layout, inclusive of nested calls | 31 | 31 |
| Building the spoken label in `Announcement::read` | 60 | 30 |
| Allocating the chunk vector in `Announcement::text` | 30 | 0 |

The contemporary before profile lost GUI line information for some frames.
The six rows above use the remaining function symbols and allocator stacks.
The K8 capture has 3,080 blocks and full source attribution. The detailed
table below compares that capture to the current 2,883. The separate
contemporary before/after totals above are directly comparable. The
November 30 executable supplies a UI counter only, so a historical
per-site delta against 2,132 cannot be reconstructed from these profiles.
The raw captures are in `target/toast-alloc-before/dhat-heap.json` and
`target/toast-alloc-after/dhat-heap.json`.

The saved K8 action profile attributes 89 allocations to formatting signal
names and 49 to formatting layout IDs. Their callers are report formatting in
`inspect.rs`. The 45 XML allocations pass through `Icon::drawing` on the
renderer, which already uses one process-wide OnceLock per built-in icon.
The 29 grid fallback allocations concern the gathered stack: the surface is
already a flex row, and the back two surfaces are positioned absolutely.

## Identity and speech

Before PORT-overlay, the announcer rebuilt a list of ordinary keyed Divs.
At 2e57d0b4 the announcer moved to one control row per (toast ID, update
revision). Reka's ToastAnnounce.vue:12–25 schedules text delivery and cancels
it at scope disposal, and lines 29–33 render the provider label and toast
text. The retained implementation must keep distinct live nodes, preserve
their order and announce updates again. The three painted toasts are a
separate limit from the live announcements.

Vue Vapor's `references/vue-minor/packages/runtime-vapor/src/apiCreateFor.ts:433–434,470–489`
allocates optional key and index refs only when the row function consumes
them. It installs an effect scope for every ordinary row. Here
`component/control.rs::Rows::mount` makes a scope and two signals for every
announcement. ADR-0025 requires a separate accessibility identity per
announcement and a fresh identity on update. Those requirements apply even
to announcements outside the three painted cards.

The trace formatting test failed before the change (two calls while making
the joined list, expected zero). The formatter now streams both labelled and
unlabelled signals into the report. Layout diffs reuse an ID string while
preserving the 14-column alignment. An icon regression exercises a second
owner after disposing the first and checks drawing identity.

Two custom toasts whose styles set relative positioning and 80 px height
occupy one 80 px cell in the gathered stack. The new scenario checks that
height plain and cold. A normal column would place both in flow. A class can
also affect a leaving toast, which the current list no longer contains.

## Checks

- Red/green lazy trace display in debug. Green in release. GUI test-target
  clippy and the primitives/shadcn test and stress clippy checks passed
  with warnings denied. The icon disposal test passed in debug and release.
- The final ordinary release binary passed Burst 30 at 2,611 against
  2,650 at load 9.87/10. Steady UI allocations were 10 at p95 against 75.
- The primitive `overlays` toast filter passed all 10 scenarios plain and
  cold, including repeat announcement and anchored toast placement. The
  overlay measure test target, action-focus update flow, cold-only toaster
  mount scenario and custom gathered layout scenario also passed both ways.
- Vega Sonner verdict scored 100/100 for each of its three demos.
- Plain `score.py --measure` ran 57 cases with zero failed commands. It
  exited 1 on two foreign regressions: `menu/open` and `menu/submenu`
  each measured 23 bindings against the pre-run 22. The coordinator
  assigned both to the in-flight SNAPSHOT-READ split of
  `Menu::content` and `open_content`. The scoreboard appends the
  measured rows even on exit 1.
- With `GUI_COLD_CHECK=1`, `score.py --measure` exited 0. All 57 cases ran,
  with zero regressions and zero failed commands. The two menu cases each
  returned to 22 bindings in the 16:57 rows, matching the original
  baseline as well. The plain and cold score runs started at loads 7.37
  and 9.74 respectively on 10 CPUs.
- An initial broader run encountered D158 stale-snapshot faults. After the
  concurrent fixes in the shared checkout, all 10 `flow_overlay` cases and
  the dropdown-dialog-toast focus flow passed plain and cold.

<details>
<summary>All-thread allocations by first symbolized project source location</summary>

Locations are the file, line and function recorded in each binary, so moving
a line can move its row. External or unsymbolized stacks are grouped.

| First project frame | Before | After |
| --- | ---: | ---: |
| `gui/src/gpu/frame.rs:3025 submit` | 129 | 129 |
| `gui/src/reactive/signal.rs:149 create` | 87 | 87 |
| `gui/src/reactive/trace.rs:24 fmt` | 74 | 0 |
| `gui/src/text/raster.rs:84 push` | 70 | 70 |
| `gui/src/text/mod.rs:1030 break_piece` | 66 | 66 |
| `primitives/src/toast.rs:187 read` | 60 | 0 |
| `gui/src/paint.rs:1043 blank` | 59 | 59 |
| `external or unsymbolized` | 53 | 53 |
| `gui/src/figure.rs:425 subpaths` | 50 | 50 |
| `gui/src/geometry.rs:213 fmt` | 49 | 1 |
| `gui/src/layout/patch.rs:1322 resolve_own` | 0 | 49 |
| `gui/src/layout/patch.rs:1325 resolve_own` | 49 | 0 |
| `gui/src/geometry.rs:392 child` | 48 | 48 |
| `gui/src/layout/mod.rs:361 new` | 48 | 48 |
| `gui/src/layout/patch.rs:159 build` | 48 | 48 |
| `gui/src/paint.rs:2157 chunk` | 48 | 48 |
| `gui/src/reactive/runtime.rs:911 adopt` | 45 | 0 |
| `gui/src/reactive/runtime.rs:927 adopt` | 0 | 45 |
| `gui/src/svg.rs:57 parse` | 45 | 45 |
| `gui/src/gpu/atlas.rs:186 upload` | 44 | 44 |
| `gui/src/element.rs:1186 into_element` | 42 | 0 |
| `gui/src/element.rs:1249 into_element` | 0 | 42 |
| `gui/src/gpu/atlas.rs:213 page_view` | 34 | 34 |
| `gui/src/reactive/effect.rs:152 {closure#0}` | 34 | 34 |
| `gui/src/text/mod.rs:1000 shape` | 32 | 32 |
| `gui/src/element.rs:334 told` | 0 | 31 |
| `gui/src/element.rs:336 told` | 31 | 0 |
| `gui/src/clock.rs:572 {closure#0}` | 30 | 30 |
| `gui/src/layout/binding.rs:527 bind` | 30 | 30 |
| `gui/src/reactive/signal.rs:251 {closure#0}` | 30 | 0 |
| `gui/src/reactive/signal.rs:257 {closure#0}` | 0 | 30 |
| `gui/src/value.rs:92 setting` | 30 | 30 |
| `primitives/src/toast.rs:164 text` | 30 | 0 |
| `primitives/src/toast.rs:191 read` | 0 | 30 |
| `shadcn/examples/stress/main.rs:52 __rust_alloc_zeroed` | 30 | 30 |
| `shadcn/src/sonner.rs:162 show_options` | 30 | 30 |
| `gui/src/layout/engine/grid.rs:0 fallback_layout` | 29 | 29 |
| `gui/src/gpu/mod.rs:2000 texture` | 27 | 27 |
| `gui/src/gpu/frame.rs:2782 submit` | 24 | 24 |
| `gui/src/gpu/chunks.rs:0 encode_items` | 23 | 14 |
| `gui/src/gpu/record.rs:212 push` | 23 | 23 |
| `gui/src/component/children.rs:46 insert` | 18 | 18 |
| `gui/src/layout/engine/cache.rs:912 store` | 18 | 18 |
| `gui/src/component/children.rs:47 insert` | 17 | 17 |
| `gui/src/text/raster.rs:151 embolden` | 17 | 17 |
| `gui/src/gpu/path.rs:157 records` | 16 | 16 |
| `gui/src/layout/binding.rs:635 resolve_mark` | 16 | 16 |
| `gui/src/figure.rs:534 move_to` | 15 | 15 |
| `gui/src/reactive/trace.rs:23 fmt` | 15 | 0 |
| `gui/src/text/mod.rs:778 pieces` | 15 | 15 |
| `gui/src/gpu/chunks.rs:114 rect` | 13 | 13 |
| `gui/src/value.rs:1040 bound` | 13 | 13 |
| `gui/src/component.rs:2240 {closure#6}` | 12 | 0 |
| `gui/src/component.rs:2241 {closure#6}` | 0 | 12 |
| `gui/src/element.rs:2226 child` | 12 | 0 |
| `gui/src/element.rs:2289 child` | 0 | 12 |
| `gui/src/gpu/chunks.rs:564 {closure#9}` | 12 | 12 |
| `gui/src/layout/patch.rs:1696 patch_children` | 0 | 12 |
| `gui/src/layout/patch.rs:1699 patch_children` | 12 | 0 |
| `gui/src/styled.rs:44 motion` | 12 | 12 |
| `gui/src/text/mod.rs:1054 break_piece` | 12 | 12 |
| `gui/src/gpu/path.rs:1007 flush` | 11 | 11 |
| `gui/src/text/fonts.rs:459 {closure#0}` | 11 | 11 |
| `gui/src/clip.rs:741 build` | 10 | 10 |
| `gui/src/figure.rs:533 move_to` | 10 | 10 |
| `gui/src/gpu/chunks.rs:265 encode` | 10 | 10 |
| `gui/src/gpu/frame.rs:889 plan` | 10 | 10 |
| `gui/src/gpu/mod.rs:1973 texture` | 10 | 10 |
| `gui/src/gpu/mod.rs:2073 push_op` | 10 | 10 |
| `gui/src/layout/binding.rs:696 get` | 10 | 10 |
| `gui/src/layout/patch.rs:1802 {closure#1}` | 0 | 10 |
| `gui/src/layout/patch.rs:1805 {closure#1}` | 10 | 0 |
| `gui/src/text/raster.rs:330 move_to` | 10 | 10 |
| `gui/src/text/raster.rs:493 coverage` | 10 | 10 |
| `gui/src/value.rs:1038 bound` | 10 | 10 |
| `gui/src/compositor/compose.rs:38 {closure#0}` | 9 | 9 |
| `gui/src/figure.rs:433 subpaths` | 9 | 9 |
| `gui/src/geometry.rs:372 default` | 9 | 9 |
| `gui/src/gpu/chunks.rs:96 record` | 0 | 9 |
| `gui/src/gpu/frame.rs:2844 {closure#15}` | 9 | 9 |
| `gui/src/layout/engine/stack.rs:1178 fill` | 9 | 9 |
| `gui/src/layout/engine/stack.rs:1406 take` | 9 | 9 |
| `gui/src/layout/engine/stack.rs:835 preliminary` | 9 | 9 |
| `gui/src/text/mod.rs:1645 metrics` | 9 | 9 |
| `gui/src/figure.rs:627 build` | 8 | 8 |
| `gui/src/gpu/frame.rs:2137 entry_ops` | 8 | 8 |
| `gui/src/gpu/frame.rs:2795 submit` | 8 | 8 |
| `gui/src/gpu/frame.rs:2796 submit` | 8 | 8 |
| `gui/src/gpu/frame.rs:2798 submit` | 8 | 8 |
| `gui/src/gpu/mod.rs:1999 texture` | 8 | 8 |
| `gui/src/gpu/record.rs:375 push` | 8 | 8 |
| `gui/src/layout/engine/stack.rs:1426 put` | 8 | 8 |
| `gui/src/layout/engine/stack.rs:861 preliminary` | 8 | 8 |
| `gui/src/layout/place.rs:105 place` | 8 | 8 |
| `shadcn/examples/stress/scenes.rs:1330 {closure#0}` | 8 | 0 |
| `shadcn/examples/stress/scenes.rs:1331 {closure#0}` | 8 | 0 |
| `shadcn/examples/stress/scenes.rs:1373 {closure#0}` | 0 | 8 |
| `shadcn/examples/stress/scenes.rs:1374 {closure#0}` | 0 | 8 |
| `gui/src/clip.rs:1021 pack` | 7 | 7 |
| `gui/src/component/control.rs:1002 order` | 0 | 7 |
| `gui/src/component/control.rs:1533 resolve_control` | 7 | 0 |
| `gui/src/component/control.rs:1537 resolve_control` | 0 | 7 |
| `gui/src/component/control.rs:1546 resolve_control` | 7 | 0 |
| `gui/src/component/control.rs:1550 resolve_control` | 0 | 7 |
| `gui/src/component/control.rs:997 order` | 7 | 0 |
| `gui/src/devtools.rs:2031 run` | 6 | 7 |
| `gui/src/element.rs:1144 with_kids` | 7 | 0 |
| `gui/src/element.rs:1206 with_kids` | 0 | 7 |
| `gui/src/element.rs:160 in_owner` | 7 | 7 |
| `gui/src/gpu/arena.rs:178 write` | 7 | 7 |
| `gui/src/gpu/path.rs:104 records` | 7 | 7 |
| `gui/src/gpu/path.rs:575 curve_set` | 7 | 7 |
| `gui/src/gpu/path.rs:931 upload` | 7 | 7 |
| `gui/src/gpu/words.rs:338 upload` | 7 | 7 |
| `gui/src/inspect.rs:0 bytes` | 7 | 7 |
| `gui/src/layout/engine/flex.rs:0 collect_flex_lines` | 7 | 7 |
| `gui/src/layout/engine/flex.rs:756 generate_anonymous_flex_items` | 7 | 7 |
| `shadcn/examples/stress/scenes.rs:1329 {closure#0}` | 7 | 0 |
| `shadcn/examples/stress/scenes.rs:1332 {closure#0}` | 7 | 0 |
| `shadcn/examples/stress/scenes.rs:1372 {closure#0}` | 0 | 7 |
| `shadcn/examples/stress/scenes.rs:1375 {closure#0}` | 0 | 7 |
| `gui/src/clip.rs:1004 pack` | 6 | 6 |
| `gui/src/clip.rs:1006 pack` | 6 | 6 |
| `gui/src/component/children.rs:82 reorder` | 6 | 6 |
| `gui/src/component/children.rs:86 reorder` | 6 | 6 |
| `gui/src/component/control.rs:1201 occurrences` | 6 | 0 |
| `gui/src/component/control.rs:1206 occurrences` | 0 | 6 |
| `gui/src/component/control.rs:1214 occurrences` | 6 | 0 |
| `gui/src/component/control.rs:1219 occurrences` | 0 | 6 |
| `gui/src/component/control.rs:1263 longest_increasing` | 6 | 0 |
| `gui/src/component/control.rs:1268 longest_increasing` | 0 | 6 |
| `gui/src/component/control.rs:518 merge` | 6 | 0 |
| `gui/src/component/control.rs:523 merge` | 0 | 6 |
| `gui/src/component/control.rs:766 read` | 6 | 0 |
| `gui/src/component/control.rs:771 read` | 0 | 6 |
| `gui/src/component/control.rs:807 commit` | 6 | 0 |
| `gui/src/component/control.rs:810 commit` | 6 | 0 |
| `gui/src/component/control.rs:812 commit` | 0 | 6 |
| `gui/src/component/control.rs:815 commit` | 0 | 6 |
| `gui/src/component/control.rs:884 commit` | 6 | 0 |
| `gui/src/component/control.rs:889 commit` | 0 | 6 |
| `gui/src/element.rs:1319 attr` | 6 | 0 |
| `gui/src/element.rs:1382 attr` | 0 | 6 |
| `gui/src/gpu/frame.rs:768 plan` | 6 | 6 |
| `gui/src/gpu/frame.rs:771 plan` | 6 | 6 |
| `gui/src/gpu/frame.rs:799 plan` | 6 | 6 |
| `gui/src/gpu/words.rs:148 write` | 6 | 6 |
| `gui/src/inspect.rs:760 clone` | 6 | 0 |
| `gui/src/inspect.rs:764 clone` | 0 | 6 |
| `gui/src/svg.rs:164 path_data` | 6 | 6 |
| `gui/src/text/mod.rs:1031 break_piece` | 6 | 6 |
| `gui/src/text/mod.rs:3923 break_fit` | 6 | 6 |
| `gui/src/text/mod.rs:3944 break_line` | 6 | 6 |
| `gui/src/clip.rs:1023 pack` | 5 | 5 |
| `gui/src/component.rs:516 into_element` | 5 | 0 |
| `gui/src/component.rs:524 into_element` | 0 | 5 |
| `gui/src/component/control.rs:159 each` | 5 | 0 |
| `gui/src/component/control.rs:160 each` | 5 | 0 |
| `gui/src/component/control.rs:161 each` | 5 | 0 |
| `gui/src/component/control.rs:162 each` | 0 | 5 |
| `gui/src/component/control.rs:163 each` | 0 | 5 |
| `gui/src/component/control.rs:164 each` | 0 | 5 |
| `gui/src/component/control.rs:280 node` | 5 | 0 |
| `gui/src/component/control.rs:283 node` | 0 | 5 |
| `gui/src/component/control.rs:358 fresh` | 5 | 0 |
| `gui/src/component/control.rs:362 fresh` | 0 | 5 |
| `gui/src/compositor/mod.rs:470 of` | 5 | 5 |
| `gui/src/engine.rs:2167 take` | 5 | 5 |
| `gui/src/engine.rs:550 {closure#0}` | 5 | 5 |
| `gui/src/figure.rs:447 subpaths` | 5 | 5 |
| `gui/src/gpu/frame.rs:880 plan` | 5 | 5 |
| `gui/src/gpu/path.rs:1143 push` | 5 | 5 |
| `gui/src/inspect.rs:235 {closure#4}` | 5 | 0 |
| `gui/src/inspect.rs:239 {closure#4}` | 0 | 5 |
| `gui/src/interact.rs:1462 refresh` | 5 | 5 |
| `gui/src/layout/engine/mod.rs:1233 settle` | 5 | 5 |
| `gui/src/layout/engine/mod.rs:1669 relayout` | 5 | 5 |
| `gui/src/layout/engine/mod.rs:1670 relayout` | 5 | 5 |
| `gui/src/paint.rs:1785 tables` | 5 | 5 |
| `gui/src/paint.rs:1788 tables` | 5 | 5 |
| `gui/src/reactive/mod.rs:209 new` | 5 | 0 |
| `gui/src/reactive/mod.rs:211 new` | 0 | 5 |
| `gui/src/reactive/runtime.rs:1918 record_write` | 5 | 0 |
| `gui/src/reactive/runtime.rs:1940 record_write` | 0 | 5 |
| `gui/src/scene.rs:198 default` | 5 | 5 |
| `gui/src/clip.rs:1157 build` | 4 | 4 |
| `gui/src/clock.rs:566 {closure#0}` | 4 | 4 |
| `gui/src/compositor/mod.rs:536 changed` | 4 | 4 |
| `gui/src/geometry.rs:277 mint` | 4 | 4 |
| `gui/src/gpu/clips.rs:705 relink` | 4 | 4 |
| `gui/src/gpu/frame.rs:2755 submit` | 4 | 4 |
| `gui/src/gpu/frame.rs:2922 submit` | 4 | 4 |
| `gui/src/gpu/path.rs:1184 merged` | 4 | 4 |
| `gui/src/gpu/path.rs:611 slot` | 4 | 4 |
| `gui/src/gpu/path.rs:612 slot` | 4 | 4 |
| `gui/src/gpu/words.rs:195 upload` | 4 | 4 |
| `gui/src/inspect.rs:1000 join` | 4 | 0 |
| `gui/src/inspect.rs:1006 ms` | 4 | 0 |
| `gui/src/inspect.rs:1018 ms` | 0 | 4 |
| `gui/src/interact/shown.rs:81 fill` | 4 | 4 |
| `gui/src/layout/engine/block.rs:911 generate_item_list` | 4 | 4 |
| `gui/src/layout/mod.rs:1303 alloc` | 4 | 4 |
| `gui/src/layout/patch.rs:167 build` | 4 | 4 |
| `gui/src/layout/patch.rs:168 build` | 4 | 4 |
| `gui/src/paint.rs:1230 record_all` | 4 | 4 |
| `gui/src/paint.rs:1772 tables` | 4 | 4 |
| `gui/src/paint.rs:2120 chunk` | 4 | 4 |
| `gui/src/paint.rs:2230 chunk` | 4 | 4 |
| `gui/src/paint.rs:535 id` | 4 | 4 |
| `gui/src/scene.rs:196 default` | 4 | 4 |
| `gui/src/scene.rs:197 default` | 4 | 4 |
| `primitives/src/toast.rs:507 {closure#2}` | 4 | 0 |
| `primitives/src/toast.rs:517 {closure#2}` | 0 | 4 |
| `primitives/src/toast.rs:682 {closure#1}` | 4 | 0 |
| `primitives/src/toast.rs:692 {closure#1}` | 0 | 4 |
| `gui/src/component.rs:1101 insert` | 3 | 0 |
| `gui/src/component.rs:1106 insert` | 0 | 3 |
| `gui/src/component/children.rs:13 clone` | 3 | 3 |
| `gui/src/component/children.rs:14 clone` | 3 | 3 |
| `gui/src/component/children.rs:20 with_capacity` | 3 | 3 |
| `gui/src/component/children.rs:21 with_capacity` | 3 | 3 |
| `gui/src/compositor/mod.rs:1747 apply` | 3 | 3 |
| `gui/src/compositor/mod.rs:569 put` | 3 | 3 |
| `gui/src/devtools.rs:1074 {closure#0}` | 3 | 3 |
| `gui/src/devtools.rs:431 {closure#0}` | 3 | 3 |
| `gui/src/devtools.rs:541 execute_one` | 3 | 3 |
| `gui/src/element.rs:1097 restyle` | 3 | 0 |
| `gui/src/element.rs:1159 restyle` | 0 | 3 |
| `gui/src/element.rs:1192 into_element` | 3 | 0 |
| `gui/src/element.rs:1198 into_element` | 3 | 0 |
| `gui/src/element.rs:1255 into_element` | 0 | 3 |
| `gui/src/element.rs:1261 into_element` | 0 | 3 |
| `gui/src/element.rs:2397 text_bound` | 3 | 0 |
| `gui/src/element.rs:2463 {closure#0}` | 0 | 3 |
| `gui/src/element.rs:2475 text_spans` | 0 | 3 |
| `gui/src/element.rs:279 clone` | 3 | 3 |
| `gui/src/element.rs:692 from_spans` | 0 | 3 |
| `gui/src/focus.rs:1067 {closure#1}` | 3 | 0 |
| `gui/src/focus.rs:1069 {closure#1}` | 0 | 3 |
| `gui/src/gpu/chunks.rs:150 prepare` | 3 | 3 |
| `gui/src/gpu/chunks.rs:596 {closure#10}` | 3 | 3 |
| `gui/src/gpu/clips.rs:836 diff` | 3 | 3 |
| `gui/src/gpu/clips.rs:910 depth` | 3 | 3 |
| `gui/src/gpu/frame.rs:2731 {closure#0}` | 3 | 3 |
| `gui/src/gpu/frame.rs:3022 submit` | 3 | 3 |
| `gui/src/gpu/mod.rs:2022 floats_to_bytes` | 3 | 3 |
| `gui/src/gpu/mod.rs:2050 icon_parts` | 3 | 3 |
| `gui/src/gpu/path.rs:1010 flush` | 3 | 3 |
| `gui/src/gpu/path.rs:1054 encode` | 3 | 3 |
| `gui/src/gpu/path.rs:849 bin` | 3 | 3 |
| `gui/src/gpu/path.rs:943 upload` | 3 | 3 |
| `gui/src/gpu/path.rs:945 upload` | 3 | 3 |
| `gui/src/inspect.rs:108 clone` | 3 | 3 |
| `gui/src/inspect.rs:482 fmt` | 3 | 0 |
| `gui/src/inspect.rs:486 fmt` | 0 | 3 |
| `gui/src/inspect.rs:782 clone` | 3 | 0 |
| `gui/src/inspect.rs:786 clone` | 0 | 3 |
| `gui/src/interact.rs:1124 mark` | 3 | 3 |
| `gui/src/layout/attrs.rs:199 resolve` | 3 | 3 |
| `gui/src/layout/attrs.rs:60 mount` | 3 | 3 |
| `gui/src/layout/engine/mod.rs:858 remember_candidates` | 3 | 3 |
| `gui/src/layout/engine/overflow.rs:174 positioned_edge` | 3 | 3 |
| `gui/src/layout/patch.rs:1027 {closure#5}` | 0 | 3 |
| `gui/src/layout/patch.rs:1145 {closure#14}` | 3 | 0 |
| `gui/src/layout/patch.rs:1171 {closure#18}` | 0 | 3 |
| `gui/src/layout/patch.rs:1174 {closure#19}` | 3 | 0 |
| `gui/src/layout/patch.rs:1183 resolve_own` | 0 | 3 |
| `gui/src/layout/patch.rs:1186 resolve_own` | 3 | 0 |
| `gui/src/layout/patch.rs:933 {closure#3}` | 3 | 3 |
| `gui/src/motion.rs:333 enter` | 3 | 3 |
| `gui/src/motion.rs:348 exit` | 3 | 3 |
| `gui/src/paint.rs:1239 record_all` | 3 | 3 |
| `gui/src/paint.rs:1718 tables` | 3 | 3 |
| `gui/src/reactive/runtime.rs:1908 record_read` | 3 | 0 |
| `gui/src/reactive/runtime.rs:1930 record_read` | 0 | 3 |
| `gui/src/reactive/runtime.rs:2613 track_render` | 3 | 0 |
| `gui/src/reactive/trace.rs:33 clone` | 3 | 3 |
| `gui/src/reactive/trace.rs:35 clone` | 3 | 3 |
| `gui/src/styled.rs:264 {closure#0}` | 3 | 3 |
| `gui/src/styled.rs:267 {closure#0}` | 3 | 3 |
| `gui/src/svg.rs:112 parse` | 3 | 3 |
| `gui/src/text/mod.rs:1028 break_piece` | 3 | 3 |
| `gui/src/text/mod.rs:1098 break_piece` | 3 | 3 |
| `gui/src/text/mod.rs:1649 metrics` | 3 | 3 |
| `gui/src/text/mod.rs:2897 take_drawn` | 3 | 3 |
| `gui/src/text/mod.rs:3772 rows` | 3 | 3 |
| `gui/src/text/mod.rs:655 family` | 3 | 3 |
| `gui/src/text/mod.rs:677 properties` | 3 | 3 |
| `gui/src/text/mod.rs:685 properties` | 3 | 3 |
| `gui/src/text/mod.rs:868 piece_as` | 3 | 3 |
| `gui/src/value.rs:1054 restyle` | 3 | 3 |
| `gui/src/value.rs:144 into_value` | 3 | 3 |
| `gui/src/value/source.rs:197 join_list` | 3 | 3 |
| `gui/src/value/source.rs:209 join_list` | 3 | 3 |
| `shadcn/src/sonner.rs:396 {closure#0}` | 3 | 3 |
| `shadcn/src/sonner.rs:501 {closure#0}` | 3 | 3 |
| `shadcn/src/sonner.rs:572 {closure#0}` | 3 | 3 |
| `gui/src/app.rs:854 route` | 0 | 2 |
| `gui/src/app.rs:860 route` | 2 | 0 |
| `gui/src/chunk/timing.rs:210 after_submit` | 2 | 2 |
| `gui/src/clip.rs:1045 refit` | 2 | 2 |
| `gui/src/clip.rs:1057 refit` | 2 | 2 |
| `gui/src/clip.rs:1105 visit` | 2 | 2 |
| `gui/src/clip.rs:715 {closure#0}` | 2 | 2 |
| `gui/src/clip.rs:724 build` | 2 | 2 |
| `gui/src/clip.rs:736 build` | 2 | 2 |
| `gui/src/clip.rs:737 {closure#1}` | 2 | 2 |
| `gui/src/clip.rs:747 build` | 2 | 2 |
| `gui/src/clip.rs:781 spaces_at` | 2 | 2 |
| `gui/src/clip.rs:852 place` | 2 | 2 |
| `gui/src/clip.rs:862 place` | 2 | 2 |
| `gui/src/clip.rs:868 place` | 2 | 2 |
| `gui/src/clip.rs:891 pack` | 2 | 2 |
| `gui/src/clip.rs:896 pack` | 2 | 2 |
| `gui/src/compositor/compose.rs:287 totals` | 2 | 2 |
| `gui/src/compositor/mod.rs:1745 apply` | 2 | 2 |
| `gui/src/compositor/mod.rs:693 between` | 2 | 2 |
| `gui/src/devtools.rs:1054 texts` | 2 | 2 |
| `gui/src/devtools.rs:1080 handled` | 2 | 2 |
| `gui/src/devtools.rs:974 point_of` | 2 | 2 |
| `gui/src/devtools.rs:996 point_of` | 2 | 2 |
| `gui/src/figure.rs:442 subpaths` | 2 | 2 |
| `gui/src/geometry.rs:441 fmt` | 2 | 2 |
| `gui/src/gpu/chunks.rs:297 encode` | 2 | 2 |
| `gui/src/gpu/frame.rs:186 words` | 2 | 2 |
| `gui/src/gpu/frame.rs:2140 entry_ops` | 2 | 2 |
| `gui/src/gpu/frame.rs:2161 layer_op` | 2 | 2 |
| `gui/src/gpu/frame.rs:2211 layer_op` | 2 | 2 |
| `gui/src/gpu/frame.rs:2960 submit` | 2 | 2 |
| `gui/src/gpu/frame.rs:2961 submit` | 2 | 2 |
| `gui/src/gpu/frame.rs:308 write_whole` | 2 | 2 |
| `gui/src/gpu/frame.rs:865 plan` | 2 | 2 |
| `gui/src/gpu/frame.rs:869 plan` | 2 | 2 |
| `gui/src/gpu/mod.rs:1663 icon` | 2 | 2 |
| `gui/src/gpu/path.rs:1033 encode` | 2 | 2 |
| `gui/src/gpu/path.rs:1034 encode` | 2 | 2 |
| `gui/src/gpu/path.rs:1035 encode` | 2 | 2 |
| `gui/src/gpu/path.rs:593 curve_set` | 2 | 2 |
| `gui/src/gpu/path.rs:696 draw` | 2 | 2 |
| `gui/src/gpu/path.rs:767 draw` | 2 | 2 |
| `gui/src/gpu/path.rs:866 bin` | 2 | 2 |
| `gui/src/gpu/record.rs:178 push` | 2 | 2 |
| `gui/src/gpu/words.rs:116 release_span` | 2 | 2 |
| `gui/src/gpu/words.rs:176 upload` | 2 | 2 |
| `gui/src/inspect.rs:0 fmt` | 2 | 2 |
| `gui/src/inspect.rs:190 fmt` | 2 | 0 |
| `gui/src/inspect.rs:194 fmt` | 0 | 2 |
| `gui/src/inspect.rs:837 fmt` | 2 | 0 |
| `gui/src/inspect.rs:841 fmt` | 0 | 2 |
| `gui/src/interact.rs:1955 set_paths` | 2 | 2 |
| `gui/src/interact.rs:2620 click_at` | 2 | 2 |
| `gui/src/interact.rs:756 of` | 2 | 2 |
| `gui/src/layer.rs:433 read_all` | 2 | 2 |
| `gui/src/layer.rs:442 read_layers` | 2 | 2 |
| `gui/src/layout/engine/mod.rs:2043 run` | 2 | 2 |
| `gui/src/layout/frame.rs:681 path_of` | 2 | 2 |
| `gui/src/layout/frame.rs:683 path_of` | 2 | 2 |
| `gui/src/layout/mod.rs:119 of` | 2 | 2 |
| `gui/src/motion.rs:1100 sample` | 2 | 2 |
| `gui/src/reactive/runtime.rs:1270 alloc_link` | 2 | 0 |
| `gui/src/reactive/runtime.rs:1286 alloc_link` | 0 | 2 |
| `gui/src/reactive/runtime.rs:879 alloc_slot` | 2 | 0 |
| `gui/src/reactive/runtime.rs:895 alloc_slot` | 0 | 2 |
| `gui/src/scene.rs:188 clone` | 2 | 2 |
| `gui/src/scene.rs:189 clone` | 2 | 2 |
| `gui/src/scene.rs:190 clone` | 2 | 2 |
| `gui/src/app.rs:1229 draw_frame` | 0 | 1 |
| `gui/src/app.rs:1235 draw_frame` | 1 | 0 |
| `gui/src/app.rs:1266 layout_diff` | 0 | 1 |
| `gui/src/app.rs:1272 layout_diff` | 1 | 0 |
| `gui/src/app.rs:2563 render_for` | 0 | 1 |
| `gui/src/app.rs:2569 render_for` | 1 | 0 |
| `gui/src/chunk/timing.rs:205 after_submit` | 1 | 1 |
| `gui/src/chunk/timing.rs:248 read` | 1 | 1 |
| `gui/src/clip.rs:1029 pack` | 1 | 1 |
| `gui/src/clip.rs:1034 pack` | 1 | 1 |
| `gui/src/clip.rs:1035 pack` | 1 | 1 |
| `gui/src/clip.rs:1036 pack` | 1 | 1 |
| `gui/src/clip.rs:716 {closure#0}` | 1 | 1 |
| `gui/src/component.rs:1643 {closure#0}` | 0 | 1 |
| `gui/src/component.rs:1650 {closure#0}` | 1 | 0 |
| `gui/src/component.rs:2287 {closure#12}` | 1 | 0 |
| `gui/src/component.rs:2288 {closure#12}` | 0 | 1 |
| `gui/src/component.rs:2492 marked` | 1 | 0 |
| `gui/src/component.rs:2493 marked` | 0 | 1 |
| `gui/src/component/children.rs:64 compact` | 1 | 1 |
| `gui/src/component/control.rs:195 {closure#0}` | 1 | 0 |
| `gui/src/component/control.rs:198 {closure#0}` | 0 | 1 |
| `gui/src/compositor/compose.rs:297 totals` | 1 | 1 |
| `gui/src/compositor/compose.rs:31 of` | 1 | 1 |
| `gui/src/compositor/compose.rs:32 of` | 1 | 1 |
| `gui/src/compositor/compose.rs:33 of` | 1 | 1 |
| `gui/src/compositor/compose.rs:34 of` | 1 | 1 |
| `gui/src/compositor/compose.rs:570 compose_into_shown` | 1 | 1 |
| `gui/src/compositor/compose.rs:633 compose_into_shown` | 1 | 1 |
| `gui/src/compositor/mod.rs:1743 apply` | 1 | 1 |
| `gui/src/compositor/mod.rs:1748 apply` | 1 | 1 |
| `gui/src/compositor/mod.rs:324 default` | 1 | 1 |
| `gui/src/compositor/mod.rs:325 default` | 1 | 1 |
| `gui/src/compositor/mod.rs:326 default` | 1 | 1 |
| `gui/src/compositor/mod.rs:327 default` | 1 | 1 |
| `gui/src/compositor/mod.rs:328 default` | 1 | 1 |
| `gui/src/compositor/mod.rs:329 default` | 1 | 1 |
| `gui/src/compositor/mod.rs:692 between` | 1 | 1 |
| `gui/src/compositor/mod.rs:704 between` | 1 | 1 |
| `gui/src/compositor/mod.rs:824 default` | 1 | 1 |
| `gui/src/devtools.rs:232 push` | 1 | 1 |
| `gui/src/devtools.rs:399 split` | 1 | 1 |
| `gui/src/devtools.rs:404 split` | 1 | 1 |
| `gui/src/devtools.rs:405 split` | 1 | 1 |
| `gui/src/element.rs:1045 common_mut` | 0 | 1 |
| `gui/src/element.rs:1228 into_element` | 1 | 0 |
| `gui/src/element.rs:1291 into_element` | 0 | 1 |
| `gui/src/element.rs:2059 layer` | 1 | 0 |
| `gui/src/element.rs:2122 layer` | 0 | 1 |
| `gui/src/element.rs:312 clone` | 1 | 1 |
| `gui/src/element.rs:450 convert` | 0 | 1 |
| `gui/src/element.rs:452 convert` | 1 | 0 |
| `gui/src/element.rs:587 clone` | 0 | 1 |
| `gui/src/element.rs:589 clone` | 1 | 0 |
| `gui/src/element.rs:983 common_mut` | 1 | 0 |
| `gui/src/focus.rs:1068 {closure#1}` | 1 | 0 |
| `gui/src/focus.rs:1070 {closure#1}` | 0 | 1 |
| `gui/src/focus.rs:1773 settle` | 1 | 0 |
| `gui/src/focus.rs:1775 settle` | 0 | 1 |
| `gui/src/gpu/atlas.rs:255 take` | 1 | 1 |
| `gui/src/gpu/chunks.rs:163 prepare` | 1 | 1 |
| `gui/src/gpu/clips.rs:651 rebuild` | 1 | 1 |
| `gui/src/gpu/clips.rs:652 rebuild` | 1 | 1 |
| `gui/src/gpu/clips.rs:663 rebuild` | 1 | 1 |
| `gui/src/gpu/clips.rs:721 decide` | 1 | 1 |
| `gui/src/gpu/clips.rs:826 diff` | 1 | 1 |
| `gui/src/gpu/clips.rs:829 diff` | 1 | 1 |
| `gui/src/gpu/clips.rs:832 diff` | 1 | 1 |
| `gui/src/gpu/damage.rs:90 group` | 1 | 1 |
| `gui/src/gpu/frame.rs:1316 publish_layers` | 1 | 1 |
| `gui/src/gpu/frame.rs:1325 publish_layers` | 1 | 1 |
| `gui/src/gpu/frame.rs:1602 damage` | 1 | 1 |
| `gui/src/gpu/frame.rs:1693 render_scene` | 1 | 1 |
| `gui/src/gpu/frame.rs:1721 render_scene` | 1 | 1 |
| `gui/src/gpu/frame.rs:1746 render_scene` | 1 | 1 |
| `gui/src/gpu/frame.rs:2159 layer_op` | 1 | 1 |
| `gui/src/gpu/frame.rs:2192 layer_op` | 1 | 1 |
| `gui/src/gpu/frame.rs:2200 layer_op` | 1 | 1 |
| `gui/src/gpu/frame.rs:2227 transient_record` | 1 | 1 |
| `gui/src/gpu/frame.rs:2228 transient_record` | 1 | 1 |
| `gui/src/gpu/frame.rs:2235 transient_slot` | 1 | 1 |
| `gui/src/gpu/frame.rs:3007 submit` | 1 | 1 |
| `gui/src/gpu/frame.rs:301 write_whole` | 1 | 1 |
| `gui/src/gpu/frame.rs:302 write_whole` | 1 | 1 |
| `gui/src/gpu/frame.rs:303 write_whole` | 1 | 1 |
| `gui/src/gpu/frame.rs:3070 refresh_bind_groups` | 1 | 1 |
| `gui/src/gpu/frame.rs:3111 refresh_bind_groups` | 1 | 1 |
| `gui/src/gpu/frame.rs:3142 refresh_bind_groups` | 1 | 1 |
| `gui/src/gpu/frame.rs:3177 refresh_bind_groups` | 1 | 1 |
| `gui/src/gpu/frame.rs:765 plan` | 1 | 1 |
| `gui/src/gpu/frame.rs:766 plan` | 1 | 1 |
| `gui/src/gpu/frame.rs:776 plan` | 1 | 1 |
| `gui/src/gpu/frame.rs:822 plan` | 1 | 1 |
| `gui/src/gpu/frame.rs:823 plan` | 1 | 1 |
| `gui/src/gpu/frame.rs:847 plan` | 1 | 1 |
| `gui/src/gpu/frame.rs:910 plan` | 1 | 1 |
| `gui/src/gpu/frame.rs:911 plan` | 1 | 1 |
| `gui/src/gpu/frame.rs:926 plan` | 1 | 1 |
| `gui/src/gpu/frame.rs:929 plan` | 1 | 1 |
| `gui/src/gpu/frame.rs:939 plan` | 1 | 1 |
| `gui/src/gpu/mod.rs:1608 glyph` | 1 | 1 |
| `gui/src/gpu/mod.rs:1677 icon` | 1 | 1 |
| `gui/src/gpu/mod.rs:1771 draw_and_wait` | 1 | 1 |
| `gui/src/gpu/mod.rs:582 give` | 1 | 1 |
| `gui/src/gpu/path.rs:1046 encode` | 1 | 1 |
| `gui/src/gpu/path.rs:1071 encode` | 1 | 1 |
| `gui/src/gpu/path.rs:1153 push` | 1 | 1 |
| `gui/src/gpu/path.rs:1167 stage_slots` | 1 | 1 |
| `gui/src/gpu/path.rs:1249 words_bytes` | 1 | 1 |
| `gui/src/gpu/words.rs:184 upload` | 1 | 1 |
| `gui/src/inspect.rs:115 clone_from` | 1 | 1 |
| `gui/src/inspect.rs:192 fmt` | 1 | 0 |
| `gui/src/inspect.rs:196 fmt` | 0 | 1 |
| `gui/src/inspect.rs:253 diff` | 1 | 0 |
| `gui/src/inspect.rs:257 diff` | 0 | 1 |
| `gui/src/inspect.rs:388 logged` | 1 | 0 |
| `gui/src/inspect.rs:392 logged` | 0 | 1 |
| `gui/src/inspect.rs:864 fmt` | 1 | 0 |
| `gui/src/inspect.rs:868 fmt` | 0 | 1 |
| `gui/src/inspect.rs:913 layout_counts` | 1 | 0 |
| `gui/src/inspect.rs:917 layout_counts` | 0 | 1 |
| `gui/src/inspect.rs:950 lines` | 1 | 0 |
| `gui/src/inspect.rs:953 lines` | 1 | 0 |
| `gui/src/inspect.rs:954 lines` | 0 | 1 |
| `gui/src/inspect.rs:957 lines` | 1 | 1 |
| `gui/src/inspect.rs:961 lines` | 0 | 1 |
| `gui/src/interact.rs:1114 take` | 1 | 1 |
| `gui/src/interact.rs:2048 pointer_moved` | 1 | 1 |
| `gui/src/interact.rs:2417 mouse_down` | 1 | 1 |
| `gui/src/interact.rs:2440 {closure#0}` | 1 | 1 |
| `gui/src/interact.rs:512 {closure#0}` | 1 | 1 |
| `gui/src/layout/changes.rs:105 trim` | 1 | 1 |
| `gui/src/layout/changes.rs:122 keep_unread` | 1 | 1 |
| `gui/src/layout/changes.rs:189 unread` | 1 | 1 |
| `gui/src/layout/engine/grid.rs:305 {closure#0}` | 1 | 1 |
| `gui/src/layout/engine/grid.rs:605 accept` | 1 | 1 |
| `gui/src/layout/engine/mod.rs:2048 run` | 1 | 1 |
| `gui/src/layout/engine/mod.rs:2462 add_hoisted_children` | 1 | 1 |
| `gui/src/layout/engine/mod.rs:2519 set_detailed_grid_info` | 1 | 1 |
| `gui/src/layout/engine/row.rs:679 generate` | 1 | 1 |
| `gui/src/layout/mod.rs:1194 find_focus` | 1 | 1 |
| `gui/src/layout/mod.rs:1474 take_extra` | 1 | 1 |
| `gui/src/layout/patch.rs:143 renew` | 1 | 1 |
| `gui/src/layout/patch.rs:334 patch` | 1 | 1 |
| `gui/src/layout/patch.rs:495 declare` | 1 | 1 |
| `gui/src/layout/patch.rs:647 match_layers` | 1 | 1 |
| `gui/src/layout/write.rs:568 {closure#4}` | 1 | 1 |
| `gui/src/layout/write.rs:607 {closure#4}` | 1 | 1 |
| `gui/src/paint.rs:1050 retire` | 1 | 1 |
| `gui/src/paint.rs:1163 record_all` | 1 | 1 |
| `gui/src/paint.rs:1165 record_all` | 1 | 1 |
| `gui/src/paint.rs:1167 record_all` | 1 | 1 |
| `gui/src/paint.rs:1171 record_all` | 1 | 1 |
| `gui/src/paint.rs:1676 tables` | 1 | 1 |
| `gui/src/paint.rs:1679 tables` | 1 | 1 |
| `gui/src/paint.rs:1683 tables` | 1 | 1 |
| `gui/src/paint.rs:1842 keep_compositing` | 1 | 1 |
| `gui/src/paint.rs:1845 keep_compositing` | 1 | 1 |
| `gui/src/paint.rs:586 subtree_ends` | 1 | 1 |
| `gui/src/reactive/runtime.rs:1295 free_link` | 1 | 0 |
| `gui/src/reactive/runtime.rs:1311 free_link` | 0 | 1 |
| `gui/src/reactive/runtime.rs:1485 propagate` | 1 | 0 |
| `gui/src/reactive/runtime.rs:1501 propagate` | 0 | 1 |
| `gui/src/reactive/runtime.rs:2150 {closure#3}` | 1 | 0 |
| `gui/src/reactive/runtime.rs:2286 {closure#3}` | 0 | 1 |
| `gui/src/reactive/runtime.rs:2482 {closure#0}` | 1 | 0 |
| `gui/src/reactive/runtime.rs:2618 {closure#0}` | 0 | 1 |
| `gui/src/reactive/runtime.rs:808 alloc` | 1 | 0 |
| `gui/src/reactive/runtime.rs:824 alloc` | 0 | 1 |
| `gui/src/text/mod.rs:2910 pin_drawn` | 1 | 1 |
| `gui/src/text/mod.rs:876 piece_as` | 1 | 1 |
| `primitives/src/toast.rs:128 clone` | 1 | 1 |
| `shadcn/examples/stress/main.rs:200 run_scene` | 1 | 0 |
| `shadcn/examples/stress/main.rs:202 run_scene` | 0 | 1 |
| `shadcn/examples/stress/main.rs:209 run_scene` | 1 | 0 |
| `shadcn/examples/stress/main.rs:211 run_scene` | 0 | 1 |
| `shadcn/src/sonner.rs:398 {closure#0}` | 1 | 1 |

</details>

## Round 2

**Burst 30 measured 2,146 UI-thread allocations.** The ceiling is 2,150, four
allocations (0.19%) above the measured median. The round saved 465 allocations
from round one's 2,611. The result is 14 above the accepted historical binary
baseline of 2,132.

| Release build and setting | Burst 30 UI allocations | Ceiling | Result |
| --- | --- | ---: | --- |
| Round-one implementation, target reinstated | 2,611 | 2,150 | FAIL |
| Typed layout, old toast speech subtree temporarily restored | 2,626 | 2,150 | FAIL |
| Final, three ordinary runs | 2,146 / 2,146 / 2,146 | 2,150 | PASS |
| Final, three runs with `GUI_COLD_CHECK=1` | 2,146 / 2,146 / 2,146 | 2,150 | PASS |

These runs used the stress harness's allocation assertion
on `--run toasts --cycles=0 --monkey=0`. The negative run reinstated the
round-one primitive in the shared checkout. Its process exited 1 and named
`click "Burst 30"` as the over-budget action. The D160 port was restored for
the final runs. Release compiles out the cold referee. A separate debug run
with `GUI_COLD_CHECK=1` and `--cold` exercised it and passed. These are
allocation counts. No timing comparison was taken.

### Speech and identity

The primitive sends each visible show or update to the toaster's window through one
scope-owned port. That window calls `gui::access::announce` and retains the handle
under the toast ID. The port matters when a promise completes outside the original
window. Dismissing a toast, replacing its message or evicting it at the limit drops
its previous handle. Disposing the toaster withdraws everything it owns. The speech
text keeps the provider label, sentence breaks and action alternative. An update
gets a fresh AccessKit child ID even when the text is identical.

The red adapter test found the old Status child and two empty Logs. After the port,
the polite and assertive Log children carry the speech. The class 26 check rejects
a second live path. The seeded referee runs five seeds with 32 groups of edits
each, drains the actual adapter deltas and compares newly spoken messages in
call order. It also compares the messages left in the full tree after dismissals
and evictions. The two snapshots show the priority and label under the appropriate Log.

### Layout

A typed viewport stack places the region in a bottom-right overlay slot, 24 px
from each edge. ADR-0027 gives a row its slot once when its keyed view mounts.
Replacing a gathered stack with a column on hover would mount new views and discard
the focused action. One flex region therefore keeps the same children across
both modes. Its fixed-width tracks have zero horizontal advance when gathered.
When expanded they form a column with a 14 px vertical gap. Two custom in-flow
surfaces of 80 and 60 px share the same left and bottom edges in an 80 px region.
The unequal-height test first exposed a 20 px alignment error in the prototype.

The hover scenario tabs to the actual Stop action and checks its focus after
both expand and gather. It checks the region's height change and reads both
component and keyed-row counters on each toggle. Setups, mounts and unmounts
must all stay at zero.

### Action-scoped DHAT and issue 238

| Across the click command, all threads | Round 1 | Round 2 |
| --- | ---: | ---: |
| Allocation blocks | 2,883 | 2,518 |
| Bytes allocated | 1,676,296 | 996,572 |
| Blocks whose first layout-engine frame is `fallback_layout` | 29 | 0 |
| Blocks with `fallback_layout` anywhere in their stack | 30 | 0 |

The release action profile covers the entire click, including work outside
the UI frame counter. Both captures filter on `click "Burst 30"`. The raw
files are `target/toast-alloc-after/dhat-heap.json` and
`target/toast-alloc-r2/verified/dhat-heap.json`. The latter used a retained
copy of the profiled executable so its symbols remained available. An unmatched
filter, `STRESS_DHAT_ACTION='no such command'`, emitted the new warning.
The lookup and warning compile only with `dhat-heap`.

**Issue 238 accounts for 30 heap allocations in this burst.** The ten mounted
rows comprise one boolean show branch, three visible toasts and six toast
pieces. Summing DHAT blocks at the two `Signal::new` calls in `Rows::mount`
gives the following breakdown.

| Mounted row kind | Row scopes | Item cell and owner bookkeeping | Place cell | Total heap allocations |
| --- | ---: | ---: | ---: | ---: |
| Boolean branch | 1 | 2 | 1 | 3 |
| Toast | 3 | 6 | 3 | 9 |
| Toast piece | 6 | 12 | 6 | 18 |
| Total | 10 | 20 | 10 | 30 |

Ten blocks hold item cells, ten hold place cells and ten grow the owners'
child storage while adopting the first signal. The row scopes themselves
come from the reactive arena. No heap block in this capture has
`Scope::new` under `mount_row`. The ten row scopes are logical nodes.
Making item and place signals lazy could save a subset of the 30 blocks:
the toast rows read their items, while the pieces consume their keys.
The 2,150 budget is met with the current engine. The coordinator owns
the ledger change rehoming issue 238 to API.

### Verification

Plain and cold runs passed all four primitive toast unit tests, eleven primitive
overlay toast scenarios, both Sonner layout scenarios, both `overlay_measure`
tests (including the ignored counter test), and the three toast scenarios in
`flow_overlay`, `flow_menu` and `initially_open`. Opening a toast measured
zero setups, zero unmounts and 11 bindings. Closing measured zero setups, five
unmounts and zero bindings in both modes.

The Vega Sonner-only verdict scored 100/100 with 0.0% pixel difference against
shadcn-vue on SonnerDemo, SonnerTypesDemo and SonnerWithDialogDemo, matching
the round-one baseline. Those images cover the demo controls. The interaction
scenarios exercise the open stack. The workspace build, format check, touched
crate clippy, dependency bans and scoreboard ratchets passed in `tools/check.sh`.

### Failure class proposal

**A ratchet looser than the step it locks.** Can the previous implementation pass
the new ceiling? Run the same deterministic assertion on the restored old code
and the final code. TOAST-ALLOC r1 measured 2,611 and set a ceiling of 2,650,
which also accepted the earlier 2,641. SNAPSHOT-READ holds the failure-class
catalogue while its changes are in flight.
