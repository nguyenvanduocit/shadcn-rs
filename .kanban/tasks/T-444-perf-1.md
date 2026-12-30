# T-444: PERF-1
> Performance work, taken only when 1.0.0 is cut (D475).

- **priority**: low
- **effort**: L

## Criteria
- [ ] Performance work, taken only when 1.0.0 is cut (D475).

```gherkin
Scenario: Issue #1274
  Given a subtree of 1,000 nodes that was hidden and shown before
  When it is shown again
  Then the layout allocates no more than resolving its root does, and `hiding_and_revealing_allocate_no_more_than_a_resolve` passes
```

```gherkin
Scenario: Issue #1209
  Given a warm page of rows with labels, spans or chunks
  When the pointer hovers a row, or a click recipient's width changes
  Then the UI thread allocates nothing for the frame
```

```gherkin
Scenario: Issue #1250
  Given a message scroller that follows its end
  When a message comes in and the scrollbar is hidden for the scroll
  Then hiding the thumb takes no round of layout
```

```gherkin
Scenario: Issue #1222
  Given 20,000 scrolled spaces and a hit table indexed once
  When a fresh frame moves every space and the pointer is hit, in a release build on a quiet machine
  Then the refit costs what ADR-0015 records, or the ADR records the new figure
```

```gherkin
Scenario: Issue #1232
  Given a chat with a keyboard, pointer and gesture trace and a known display interval
  When input is joined to presentation and missed frames are attributed
  Then report gesture p95 separately from individual input delays and verify UI, render and GPU budgets separately from compositor waits
```

```gherkin
Scenario: Issue #1233
  Given a measured conversation with unchanged messages and a visible range
  When the reader scrolls for three frames with no other input
  Then resident content needs no recording or layout because of scrolling and a visible turn keeps its state
```

```gherkin
Scenario: Issue #1234
  Given a settled conversation and a closed menu
  When a frame with no frame cause records or lays out content
  Then distinguish missing attribution from idle work and verify a genuinely idle frame redraws nothing
```

```gherkin
Scenario: Issue #1235
  Given a conversation changing one reply with the rest of the thread unchanged
  When the detector counts unchanged work
  Then identify which operations produced unchanged output and verify the edit costs its own size as the thread grows
```

```gherkin
Scenario: Issue #1257
  Given a group at a small scale whose shown pixels just fit the largest texture
  When it is drawn through a layer
  Then the layer takes the memory of what shows on the screen, not of the group's own pixels
```

```gherkin
Scenario: Issue #1276
  Given a table of 1,000 rows whose columns are wider than the text that changes
  When that text changes and its column keeps its width
  Then the table reads no more cells than it does with 100 rows
```

## Notes

- lane: normal
- status: parked
- round: 0
- note: None of this blocks a task before then.

### Open issues
- #1274 (open, minor) · 2026-12-29 · agent · from Cove T-251 · owner PERF-1: `hiding_and_revealing_allocate_no_more_than_a_resolve` (crates/gui/src/layout/tests/peer.rs) fails on master, plain and cold: showing the subtree again allocates 12 times, resolving it 11. The same with D573's rule turned off, so not from it; which commit brought it was not looked for.

- #1257 (open, long-term) · 2026-12-28 · agent · from #1255 · owner PERF-1: a layer is made at the group's own size, however small it is drawn. By arithmetic, a group of 16,360 px a side at 1/20 takes 16,360² × 4 bytes, about 1 GiB, to show 818 px; `LAYER_BUDGET` (64 MiB) bounds only the layers kept. Drawing such a group straight (D563) or at a smaller raster scale (#1256) well below the texture limit would end it. Beside it: an image first drawn straight gets its mip levels on the CPU in that frame, and its first level is uploaded a second time; not timed. | 2026-12-28 agent: D566 reads such a layer by up to 16x16 taps a pixel, 11 to 15 ms of GPU a frame at .06 on a board of 10,400 px (docs/m10/shrunk-layer-read-2026-12-28.md). Mips of the layer would make that a tap or two and hold below .05, where 16 taps are too few. A hit test reads the same texels, and shrunk layers one in another multiply them: two at 1/16 are 65,536 texels for one point.
- #1232 (open, long-term) · 2026-12-26 · agent · from FIELD-FOLLOWUP · owner PERF-1: In separate Cove samples of 40 logs, 28 input-latency events carry compositor jank and 22 over-budget events carry GPU jank. Split gestures, scheduling and app work when checking presentation at 1.0.0. See docs/m10/field-followup-2026-12-26.md. | 2026-12-28 agent: in one decoded Mac half hour, 81% of the frames with under 8 ms of work in each stage reached the screen 33 to 50 ms after they began, so the 50 ms threshold sits on the normal path; look there first. Part of the count is false (#1246). See docs/m10/field-followup-2026-12-28.md.
- #1233 (open, long-term) · 2026-12-26 · agent · from FIELD-FOLLOWUP · owner PERF-1: The 40 sampled scroll-row-work triggers each have one resident Record caused by Scroll. Resolve the recurring keyed chat subtree and separate resident work from rows entering the window. Compare #1096. | 2026-12-28 agent: 2 in 13.8 Mac hours, both on eab2f039, against 11.9 an hour from 12-23 to 12-26; none in 7.7 hours on 25793bcf and later. Which change did it is not known.
- #1234 (open, long-term) · 2026-12-26 · agent · from FIELD-FOLLOWUP · owner PERF-1: The 40 sampled steady-redraw triggers have no frame cause, yet individual operations include Mail, Scroll and Timer. Trace cause propagation before attributing this to idle rendering. | 2026-12-28 agent: none in 13.8 Mac and 5.6 iPhone hours, after 3 in the 46 hours before.
- #1235 (open, long-term) · 2026-12-26 · agent · from FIELD-FOLLOWUP · owner PERF-1: In 40 waste triggers, recorded and laid-out chat content recurs among the timed entries. Identify the sites with unchanged output before changing invalidation. | 2026-12-28 agent: still there, 14.4 an hour on the Mac (8.3 from 12-23 to 12-26) and 18.5 on the iPhone (36.8).

- #1250 (open, minor) · 2026-12-28 · agent · from #1244 · owner PERF-1: a message scroller that follows its end hides its scrollbar as it scrolls itself (`hide_scrollbar`, the effect "No scrollbar while the engine scrolls the thread itself" in crates/shadcn/src/message_scroller.rs). The thumb's `display` is a layout property, so that is one more round of layout in every such frame, and often the fourth. Take the thumb out of layout, so that hiding it is paint only (docs/m10/proposal-1244-pass-limit.md, "What the rounds do").
- #1222 (open, minor) · 2026-12-26 · engineer · from fast tests · owner PERF-1: the refit of the hit index over 20,000 spaces has not been timed since 3a476797: its test hit a table without an index, so every hit built one and no frame's tree was refit, until cc93dd31. A debug build beside other tests now gives first hit 33.3 ms, refit 19.9 ms, packed again 35.8 ms, misses 16 to 30 µs; ADR-0015's release figures are 3.9–9.5 ms, 0.3–0.8 ms, 0.9–1.9 ms and 0.11–0.34 µs. Every debug figure is higher, so this shows no regression yet. Run: `cargo test --release --locked -p gui --test shown_frames the_space_tree_over_twenty_thousand_spaces_costs_what_adr_0015_records -- --exact --nocapture`.
- #1209 (open, minor) · 2026-12-26 · engineer · from #187 · owner PERF-1: a warm frame allocates where the tests want nothing: the *_allocates_nothing tests of crates/gui/tests/interaction.rs (16 bytes each) and presented_routing.rs recipient_width_edit_keeps_paint_allocation_count (one allocation per width edit). The commit that brought it is not known.
- #55 (open, long-term) · 2026-11-27 · orchestrator · from K4e · owner PERF-1: A resolve of a node with n children allocates a count growing with log2 n (n=10: 6, 80: 9, 640: 12, 5000: 15 per pass; a Vec of ~160-byte items rebuilt from empty each layout, likely the flex item list in layout/engine/flex.rs). Hide/reveal adds a constant on top (test hide_and_reveal_allocate_alike_at_ten_and_a_thousand_nodes). Keep a per-node scratch for it. | 2026-11-29: L2 replaces the flex item list; L2 should keep this at zero. | 2026-12-07 orchestrator: re-homed M14->POST-RELEASE: user-approved triage 2026-12-07: owner milestone has no ledger task (old M-plan, BACKLOG, F3/F4, text/a11y); field data ranks it after release | 2026-12-26 triage: re-homed POST-RELEASE->PERF-1; kept open, needs a run or a closer read to confirm
- #179 (open, long-term) · 2026-11-30 · owner · from GATE-LAY · owner PERF-1: GATE-LAY (D133, 6cc17ae8, loaded): instructions vs B0 (1010dd0a) rose engine-wide: badge control +61.1% (0.04M->0.06M), tabs +52.3%, select +30.7%, command +110.5%; allocations at or below B0, all PASS, run B within noise of run A. Not slice-specific (control rose), so not a GATE-LAY blocker; bisect since 1010dd0a with --baseline= before RELEASE bench (extends issue 146). | 2026-12-07 orchestrator: re-homed M12->POST-RELEASE: user-approved triage 2026-12-07: owner milestone has no ledger task (old M-plan, BACKLOG, F3/F4, text/a11y); field data ranks it after release | 2026-12-26 triage: re-homed POST-RELEASE->PERF-1; kept open, needs a run or a closer read to confirm
- #189 (open, long-term) · 2026-11-30 · orchestrator · from LAY-DIRTY · owner PERF-1: LAY-DIRTY r1 review (Claude), measured: a one-row in-box rename (label 28->56 px, no geometry change elsewhere) inside a CSS grid column of N flex rows reruns grid track sizing over every item: layout_calls 415 / 4015 / 40015 at n=100/1k/10k (misses constant 8, layout_scan constant 4, cold-equal). Typed, flex, block, baseline and wrap containers stay constant. Grid algorithm, not dirty discovery; needs per-track contribution reuse if grid lists must scale. | 2026-12-01 owner: re-homed RELEASE->POST-RELEASE: triage: long-term grid track reuse; typed, flex, block and wrap stay constant | 2026-12-26 triage: re-homed POST-RELEASE->PERF-1; kept open, needs a run or a closer read to confirm
- #642 (open, long-term) · 2026-12-07 · orchestrator · from ENGINE-COMMIT · owner PERF-1: ENGINE-COMMIT: a structural append still allocates 49/53/55 times in the build phase at 16/1024/4096 rows (ENGINE_COST-MEASURE append built_alloc), slowly rising with n; it is component/reactive code (component.rs, reactive/), held by ENGINE-BUGS. Repro: cargo test --release --locked -p gui --test engine_cost append_split -- --ignored --nocapture. | 2026-12-26 triage: re-homed ENGINE-BUGS->PERF-1; kept open, needs a run or a closer read to confirm
- #643 (open, minor) · 2026-12-07 · orchestrator · from ENGINE-COMMIT · owner PERF-1: ENGINE-COMMIT: LayoutTree::rebuild_from takes the tail with split_off (one allocation per structural layout); keeping it needs the take_before buffer that app.rs layout_diff consumes to be handed back. app.rs is held by ENGINE-BUGS. | 2026-12-26 triage: re-homed ENGINE-BUGS->PERF-1; kept open, needs a run or a closer read to confirm
- #644 (open, minor) · 2026-12-07 · orchestrator · from ENGINE-COMMIT · owner PERF-1: ENGINE-COMMIT: layer::Stack::of(frame) builds a fresh stack on every paint tables() pass (a few allocations per record; src/layer.rs, not claimed). Retain its entries vec across records. | 2026-12-26 triage: re-homed RELEASE->PERF-1; read in the code at a96aefa3, still there
- #645 (open, minor) · 2026-12-07 · orchestrator · from ENGINE-COMMIT · owner PERF-1: ENGINE-COMMIT: issue 83's bench half is not done: the bench does not report whether a page's steady round moved, and the D080 commit ceilings in crates/shadcn/bench.rs are not lowered. Engine half landed: own commit allocations are 0 on steady animated frames (engine_cost a_steady_animated_frame_commits_nothing_of_its_own); what is left is wgpu-internal (~107/frame on a spinner, gui::gpu::wgpu_allocations). Lower the ceilings to the own count on the next release bench. | 2026-12-26 triage: re-homed RELEASE->PERF-1; kept open, needs a run or a closer read to confirm
- #646 (open, minor) · 2026-12-07 · orchestrator · from ENGINE-COMMIT · owner PERF-1: ENGINE-COMMIT: the path arenas' free lists (gpu/arena.rs) double now and then while a turning path's ranges fragment them (2 allocations at frames ~100 and ~228 of a spinner), bounded by the path cache's 60-frame window. Pre-size the free list to the live ranges if an exact zero is wanted. | 2026-12-26 triage: re-homed RELEASE->PERF-1; kept open, needs a run or a closer read to confirm
- #649 (open, long-term) · 2026-12-07 · orchestrator · from ENGINE-COMMIT · owner PERF-1: ENGINE-COMMIT r2 Claude review NIT: gpu/mod.rs shape_paths keeps each box's path SHAPE_FRAMES=8 frames and sweeps every end_frame; a box whose bounds change every frame (scale animation) never hits the cache and pays a hash insert + sweep and holds up to 8 frames of paths. | 2026-12-26 triage: re-homed POST-RELEASE->PERF-1; read in the code at a96aefa3, still there
- #650 (open, long-term) · 2026-12-07 · orchestrator · from ENGINE-COMMIT · owner PERF-1: ENGINE-COMMIT r2 Claude review NIT: FrameWork scratch (built.flat, op lists, globals, bytes) keeps its largest capacity for the renderer's life; SPARE_LISTS caps count not size, so one huge frame keeps its memory. Bounded by the biggest frame seen; consider shrink-to-fit after N small frames. | 2026-12-26 triage: re-homed POST-RELEASE->PERF-1; read in the code at a96aefa3, still there
- #695 (open, minor) · 2026-12-08 · orchestrator · from LIST-ANCHOR · owner PERF-1: D255 worst case: opening an item-aligned Select over about 1,000 rows under 1 px each builds up to one viewport of rows per side in at most 3 passes before the first present. performance-dx-lead must time the opening frame on a quiet machine at RELEASE. If it is over budget, revisit D255. | 2026-12-26 triage: re-homed RELEASE->PERF-1; kept open, needs a run or a closer read to confirm
- #710 (open, long-term) · 2026-12-08 · orchestrator · from GUI-TEXT-RANGE · owner PERF-1: D258 marks: each edit rebuilds the boxes of every mark on the node, O(marks), not only the marks the edit touched or the visible ones. TEXT-RANGE-MEASURE shows 2,000 box rebuilds for one edit with 2,000 marks and 35 visible fills. Found in the GUI-TEXT-RANGE r1 Claude review. Revisit if field data shows more than about 1,000 marks per node. | 2026-12-26 triage: re-homed POST-RELEASE->PERF-1; kept open, needs a run or a closer read to confirm
- #723 (open, minor) · 2026-12-09 · orchestrator · from FRAME-SLOT · owner PERF-1: The D260 four-page B0 substitute does not reach zero. On a 10-CPU machine below the load limit, pre-FRAME-SLOT SELECT-ALIGN and GUI-INTRINSIC docs binaries both reproduce select/message-scroller/popover/card median total allocations 13/25/1/1 and peak commit 10/653/2/0. FRAME-SLOT median totals stay 13/25/1/1; peaks are 10/657/2/0. Message-scroller exceeds the existing cap of 24 on both sides. ENGINE-COMMIT issue 646 already tracks separating rendering and wgpu costs and distinguishing moving from still bench frames. D238 reserves the all-page run for RELEASE. | 2026-12-26 triage: re-homed RELEASE->PERF-1; kept open, needs a run or a closer read to confirm
- #737 (open, long-term) · 2026-12-09 · owner · from GUI-MONO-2A · owner PERF-1: GUI-MONO cumulative runtime gate: each batch passed D265 (+3% per MONO_COST case against its own baseline), but dispatch adds up to +3.27% against the pre-1a baseline in measure-gui-mono.md. Concurrent input and focus edits confound it. Decide whether D265 is per batch or cumulative, and re-measure cumulatively on a quiet machine at a commit pair (before c9f95722 vs now) without changing the shared checkout. | 2026-12-26 triage: re-homed performance-dx-lead->PERF-1; kept open, needs a run or a closer read to confirm
- #755 (open, long-term) · 2026-12-09 · orchestrator · from GUI-MONO-GUARD · owner PERF-1: The generic-edge scan (tools/edgescan, check.sh) starts from a per-file debt baseline: about 650 findings in ~160 files of gui, gui-tls, primitives and shadcn that are generic over a closure or element and either have a fat body or hand a closure literal to another generic fn (tools/edgescan/allow.tsv rows 'debt=N'). Biggest: gui element.rs, app.rs, holder.rs, value/source.rs, engine/turn.rs, shadcn calendar/select/questionnaire/sidebar/table. Erase them per handoff-gui-mono forms G/D/P (or give a keep reason) and lower each debt count; the scan fails when a count is not lowered. | 2026-12-09 owner: re-homed GUI-MONO->GUI-MONO-DEBT: the burn-down task owns the per-file ceilings; 623 findings in 157 files after r3 | 2026-12-26 triage: re-homed GUI-MONO-DEBT->PERF-1; read in the code at a96aefa3, still there
- #764 (open, minor) · 2026-12-09 · engineer · from RANDOMSTATE-AUDIT · owner PERF-1: D114: the million-entry check teardown benchmark varied by more than 20% after D280. Baseline String and boxed caller teardown were 15.24 and 33.74 ns/entry. Post-change observed 17.33/41.15, 18.48/36.59 and 28.05/57.59. The latter two runs had one-minute load 9.67 and 7.75 on 10 CPUs. Allocations stayed at 1 and 1000021. Plain drop controls also varied. Repeat the optimized engine/disposal_cost.rs fixture on an otherwise idle host before drawing a latency conclusion. | 2026-12-26 triage: re-homed RELEASE->PERF-1; kept open, needs a run or a closer read to confirm
- #833 (open, long-term) · 2026-12-09 · orchestrator · from SCALE-DELIVER · owner PERF-1: Claude r1 PLAUSIBLE P1, unmeasured: receives_geometry cannot distinguish a pass_through handler with a hittable descendant from pointer-only handlers below pass_through_all. Splitter drag and sidebar icon mode may publish geometry proportional to their contents when the blanket gate toggles. Measure the case, then avoid unreachable pointer-only records while preserving keyboard activation, focus and IME for shown controls. The layout folds this distinction into Behaviour::pass_through. | 2026-12-26 triage: re-homed SCALE-DELIVER-FOLLOW->PERF-1; kept open, needs a run or a closer read to confirm
- #909 (open, minor) · 2026-12-10 · orchestrator · from SCROLL-SPACE · owner PERF-1: message-scroller bench best instructions rose 302,020 -> 354,925 (+17.5%) at SCROLL-SPACE 6c7ac438 (d6fff50c -> 6c7ac438, rev-by-rev bisect in docs/m10/list-bench-recheck.md); commit allocations 657 -> 660 in the same commit. FIELD-WIRE ef64df68 adds +12.9K (+3.6%), the rest of the FIELD chain +4.9K; with profile off HEAD is 359,329 so field recording is 3.7% of 373,010. Cumulative +23.5% over LIST-COORDS (D114 +20% filing line), +11% over bench.baseline.json. Steady p95 and allocations/frame unchanged. Needs the SCROLL-SPACE/compositor owner to say whether the per-commit resolve cost on this page is accepted, or to cut it; then raise bench.baseline.json for message-scroller. | 2026-12-10 performance-dx-lead: re-homed RELEASE->STEADY-INSTR: D333: the +52,905 instructions are per steady frame at rest (bench.rs steady_round), not per scroll run; ADR-0048 s3 resolves only changed scroll subtrees, so the cost is not what the ADR buys and is not accepted blind. Checkable next step: STEADY_INSTR-MEASURE harness (per-phase gui::instructions around draw_frame, Compositor::apply_at, compose, rehover_shown at 10/1e3/1e5 rows) names the function; pass = steady instr independent of rows and message-scroller <= 320K on a quiet machine, or ACCEPT with ADR-0048 s4 band as payoff, then raise bench.baseline.json. Brief: docs/m10/list-bench-recheck.md section SCROLL-COST. Must settle before RELEASE (timings become baseline there). | 2026-12-10 orchestrator: re-homed STEADY-INSTR->RELEASE: baseline raise waits for a quiet-machine bench run (load below 5); deterministic gate STEADY_INSTR-MEASURE holds (rows 1,000 vs 100,000 within 0.35%, steady_instr_focus green). Cause fixed (issue 921): message-scroller 372,857 -> 335,525 at load 8 to 11; remaining ~200K is the list after-layout hook (separate issue, pre-dates SCROLL-SPACE) | 2026-12-26 triage: re-homed RELEASE->PERF-1; kept open, needs a run or a closer read to confirm
- #934 (open, minor) · 2026-12-10 · orchestrator · from INSTR-THREAD · owner PERF-1: bench.baseline.json (B0) instruction numbers were whole-process on macOS (render + telemetry threads included); INSTR-THREAD makes them per-thread on Apple silicon, so the baseline needs a re-baseline on a quiet machine before the next bench comparison. Also bench.rs:33-34 doc says 'the process on macOS' (stale; STEADY-INSTR holds the file). | 2026-12-26 triage: re-homed performance-dx-lead->PERF-1; kept open, needs a run or a closer read to confirm
- #1007 (open, minor) · 2026-12-11 · triage · from APPEND-ALLOC · owner PERF-1: The command filter at 10,000 rows allocates 2.27 MB, up from 1.50 MB (D384). | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1008 (open, minor) · 2026-12-11 · triage · from APPEND-ALLOC · owner PERF-1: A frame after an append makes 7 to 8 allocations more than before 3a476797, at any size (D384). | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1010 (open, minor) · 2026-12-11 · triage · from FIELD-OBS-OPS · owner PERF-1: scroll_10k seems to shape each entering row's text twice, once in layout and once in paint. D491 may have fixed it since. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1091 (open, minor) · 2026-12-12 · triage · from SCROLL-OVERFLOW-RANGE · owner PERF-1: A box hidden on both axes that code scrolls (docs/research-2026-12-12-scroll-range-root.md, 5.A). | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1094 (open, minor) · 2026-12-12 · triage · from SCROLL-OVERFLOW-RANGE · owner PERF-1: The cost of the scroll permission check on each wheel event (D407). | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1096 (open, minor) · 2026-12-12 · triage · from STEADY-LIST-HOOK · owner PERF-1: The message-scroller bench script misses its budget: p95 36.59 ms against 18 ms, 656 commit allocations against 24. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1097 (open, minor) · 2026-12-12 · triage · from LAYOUT-BRIDGE · owner PERF-1: The instruction margin for the layout hot path was never set. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1155 (open, minor) · 2026-12-13 · triage · from LIST-WINDOW-ROWS · owner PERF-1: The release Select fixture does not count built rows and planned keys. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1156 (open, minor) · 2026-12-13 · triage · from LIST-WINDOW-ROWS · owner PERF-1: Steady list instructions rose 1.8 to 2.9%, and the flat control rose 2.4% with them. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1158 (open, minor) · 2026-12-13 · triage · from LIST-WINDOW-ROWS · owner PERF-1: frame_slot_measure is 5 allocations over its cold ceiling at every size. 31cb28d3 changed this path; not run since. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm | 2026-12-26 engineer: run plain, 107 allocations for an insert against 105, the same in a build of 2026-12-25 as after D534
- #1167 (open, minor) · 2026-12-13 · triage · from LIST-EXTENT-CAP · owner PERF-1: reorder_with on an unmounted list keeps the old heights until a layout, so tests/extent_alloc.rs fails. A reorder can also pass the 8,192 run cap. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1276 (open, long-term) · 2026-12-30 · engineer · from TABLE-CONTRIBUTION · owner PERF-1: A change inside a table cell that leaves its column widths as they were still makes the table read the kept width pair of every cell again (`constraints_of`, typed/table.rs), O(cells) cache hits. Read in the code, not measured. Keeping each row's constraints, or comparing the changed cell's pair before going up, would make it the size of the change (D519).
