# Goals backlog: the 2026-11-29 prompts, kept for after APP

**Superseded as the working list on 2026-11-30 (D111–D114).** The live list is `docs/m10/goals-2026-11-29.md`
(one page). This file keeps the full prompts of the parked tasks (K4f, K5, K5C, P12, RTRACE, V5–V8, V12, L2F, L3,
S9, S14R, V6) and the old per-family K7/S8 prompts, whose fold-ins (backlog items, virtual_list moves, budgets)
the PORT-<family> tasks still owe. Pick from here after APP; measure the before and after with `tools/score.py`.

D185 supersedes the Chrome reference in the archived S9 prompts. Current runs use the
React Radix example or Vue fallback named in `crates/shadcn/verdict/react/demos.tsv`.

# Goals and `/goal` commands, in order (2026-11-29)

Source of the order: D060–D065 and D069 in `docs/decisions.tsv`; the plan section "Sắp xếp lại ngày 2026-11-29";
the ledger (`python3 .claude/guard/guard.py status`). Each code block is one complete command: paste it as it is.
Goals in the same step can run at the same time.

Every goal follows the same rules, so they are not repeated in each one:
- Start the task in the guard (`claim` its paths, then `start`). Launch the engineer with `[guard:<TASK> r1]`.
- Before code: peer research with refx, plus red failure-class tests (AGENTS.md "How we decide and build").
- The four rules of 2026-11-29 apply (AGENTS.md, review skill §2 and §2b): the bridge rule, the threat model for
  user code, one seeded generator with a referee per engine area, and one review hunt per task (later rounds
  verify).
- When the engineer reports done: run the `review` skill (Codex + Claude, independent). Fix root causes within the
  cap. A failure class that repeats goes to the architect, not into another round.
- While fixing, run only narrow tests. At the end run the workspace plain and with `GUI_COLD_CHECK=1`, plus fmt and
  clippy. Benchmarks only when the 1-minute load is below the CPU count.
- Settle the task's issues with `guard.py resolve` or `guard.py rehome`; `done` refuses while any is open.
- Commit once the review passes. Record the finished item and its commit in `docs/m10/progress.md`.

## MVP first (D104, the user's goal of 2026-11-30)

Reach every objective at MVP level so an app can be built; performance and deep problems come later. This
overrides the acceptance in every prompt below:
- **Done** = the tests of what changed pass (touched modules, their test files, the task's scenarios, those also
  with `GUI_COLD_CHECK=1`), the touched demos score no lower than `crates/shadcn/verdict/baseline/vega.tsv`, the
  workspace builds, and fmt and clippy are clean. No full workspace test run, stress suite or all-page bench as a
  routine step (D106).
- **Performance** is measured once at the end and recorded, not gated. It blocks only on a regression an app user
  would notice: a remount where state should be kept, per-row work in a long list, a steady frame that redraws.
- **Failure-class tests** only for classes that can break an app: panic part-way, disposal mid-flight, re-entry,
  nesting, identity across change. No exhaustive referees or generators beyond what exists.
- **Review**: one round (Codex + Claude). IMPORTANT = breaks app behaviour or data. Everything else is filed with
  `guard.py issue` against a parked task. A second round only verifies fixes.
- **Parked until after APP**: K4f, K5, P12, RTRACE, V5, V7, V8, V12, L2F, L3, S9 (vega >= 99), S14R, K5C, V6. Their
  prompts stay below for later.

| Step | Goals | Depends on |
|---|---|---|
| 1 | ~~S9A~~ done · ~~K4GREEN~~ done · L2 (close at r5 on correctness) | — |
| 2 | SLICE | K4GREEN |
| 3 | K6 (lean: typed parts for tabs and select, compile-fail tests; no build-time gate) | L2, SLICE |
| 4 | **GATE** (functional: the slice works with run-once + K6 + Lay; numbers recorded) | SLICE, K6, L2 |
| 5 | K7 then S8, family by family: base → form → overlay → menu → data → content | GATE |
| 6 | K8 (also drops devtools' render counter, since K4f is parked) | last S8 family |
| 7 | **APP** | K8 |
| later | K4f · K5 · P12 · RTRACE · V5 · V7 · V8 · V12 · L2F · L3 · S9 · S14R · K5C · V6 | APP |

### APP: the MVP app (critical, last step of the MVP)

```
/goal [guard:APP r1] Build a real sample app at crates/shadcn/examples/app from shadcn components only, on the run-once model: a sidebar layout with a dashboard page (cards, chart), a form page (input, textarea, select, combobox, checkbox, radio, switch, slider, date picker, validation and submit), a data page (table over 100,000 rows with sort, filter and a row dialog), tabs, dropdown and context menus, a command palette (⌘K) and toasts. No gui or primitives calls outside what shadcn exposes; anything missing that an app needs is filed with guard.py issue against its family. Every flow has a Scenario test (open, type, submit, sort, filter, navigate, close) that passes plain and with GUI_COLD_CHECK=1. Record what was hard to write as an app author in docs/m10/app-notes.md: that is the input for the post-MVP work. Done when it runs locally with `cargo run -p shadcn --example app`, its tests pass and the local workspace run is green.
```

---

## Step 1

### S9A: register and land the vega ratchet (side)

```
/goal [guard:S9A r1] Take over the vega ratchet already in the working tree (uncommitted: crates/shadcn/verdict/ratchet.mjs, floor.tsv 64->85, baseline/vega.tsv, shadcn button/button_group/card/code_block/empty/input_group/progress/questionnaire/alert_dialog, design/{handle,parts,vega}.rs, gui value.rs Field::BackgroundClip, paint.rs, shape.rs, styled.rs, tests/decoration.rs). First check that no other session is still editing these files (ps, mtime). Claim exactly those paths. Goal: no demo below crates/shadcn/verdict/baseline/vega.tsv, the floor raised to the score reached, and BackgroundClip has a decoration test that fails without the change. Run verdict on the affected demos against vega and shadcn-vue in Chrome; record deliberate deviations in better.tsv. Run the review skill (cap 3), then commit only those paths. Do not touch K4GREEN paths.
```

### K4GREEN: the joint K4d/K4e checkpoint goes green (critical, cap 2)

```
/goal [guard:K4GREEN r1] Make the joint K4d/K4e checkpoint green. Read first: docs/m10/k4d-k4e-ship-review.md, docs/m10/runs/K4d/r5-report.json and the r5-*.output logs, D045, D060 and D063 in docs/decisions.tsv, and `python3 .claude/guard/guard.py issues K4GREEN`. Acceptance: (1) cargo test --workspace --locked passes, plain and with GUI_COLD_CHECK=1. Known reds: retained::paint_holds_the_same_across_grow_and_shrink_cycles; dispatch_kinds a_panic_in_any_user_code_... (cold, 20 cases); shown_reads at interact.rs:1766; 14 gui allocation tests in r5-gui-middle-cold plus text_alloc and primitives laid_out_alloc tabs, which fail only under cold; cell_fields and obligations (Holding/Homes, Waiting). For each one, find whether the defect is in the engine or in how the test or oracle counts the cold path, before changing any assertion or budget. Changing a budget needs performance-dx-lead. (2) Stress in CI passes (toasts allocation budget, dashboard script 'click @0', 'made with no scope'), and docs --bench runs every page (form_stepper, select). SLICE needs a working legacy select for its before measurement. (3) D045: A/B against docs/m10/k4d-bench/before.txt, same machine and build, load below the CPU count. Attribute the +7 allocations per frame per page (badge 1->8 ...); a like-for-like regression blocks. Measure exit_until when a windowed list scrolls. (4) Every K4GREEN issue ends with `guard.py resolve N fixed NOTE` naming a regression test that fails before the fix, or `guard.py rehome N OWNER NOTE`. Apply the bridge rule in AGENTS.md: a defect only on the legacy path or the legacy/run-once seam goes to K8 unless it fails a CI test. Rewrite the CLIP dispatch-queue repro that was lost from /tmp into the repo. (5) The task ends when the local workspace run is green on the committed tree, with a fresh bench baseline committed at that commit (D102: GitHub CI is not a gate). Failure classes that apply: 13, 15, 16, plus cold/live isolation.
```

### L2: typed one-pass layout engine (critical)

```
/goal [guard:L2 r1] Build the typed one-pass layout engine per ADR-0027 (revision of round 3) and the L2 row of M12 in docs/plan-2026-11-21.md. Read: ADR-0027, docs/m10/adr27-revision-r{1,2,3}.md, crates/gui/tests/chrome_one_pass/ (23 fixtures, .typed), crates/gui/src/layout/engine/, commit a1d3d8d (fill_in_hug_row and percent_indefinite already match Chrome; tests/common/oracle.rs and chrome_layout.rs exist), issue "resolve allocates log2 n" (M14) and the K4c sticky-origin issue (owner K5: do not build it here, but leave the API room for it). Peer research first (refx peers layout -a layout: Taffy, Flutter RenderFlex, Compose Row/Column, Zed/Torin cache bugs) -> docs/research-2026-11-29-l2.md. Failure classes: cache invalidation, min/max clamp in every branch, fit shrink loop, fill freeze at min/max, AtMost not enough room, panic in measure. Extend the layout area's seeded generator and referee before asking for review. Acceptance: each child is measured at most twice plus one layout (counter test), slot size in [min,max] in Exact/AtMost/Unbounded, the engine matches Chrome on all 23 fixtures, a row whose items need CSS keeps the whole container as flex(), steady frame layout allocates 0, retained and referee tests pass under cold. Use only the paths of layout/engine and the new module; the binding to retained nodes goes through one integration owner (ask the engineering-manager if K4GREEN holds layout/patch.rs).
```

## Step 2 (after K4GREEN)

### SLICE: tabs, select and a virtual-list page end to end (critical, top priority)

```
/goal [guard:SLICE r1] Build the vertical slice per docs/m10/slice-plan.md, docs/m10/arch-slice.md, docs/m10/perf-slice.md, docs/research-2026-11-27-slice.md, ADR-0037 and D055-D057. shadcn tabs/select take the closure-slot form (tabs(bind, |cx| ...), D055), no interim builder; run-once and old components share one mount until K8 (ADR-0037), no legacy(element). Step 1: measure "before" on the legacy path (same harness, counting allocator, release, M4, load<10). Hard gates D056: kept tab change = 0 mount/unmount, allocations equal at 5 and 500 tabs; select open/close = 0 option mounts. D057: the set of nodes whose bindings ran is pinned. The virtual-list page uses virtual_each and moves list/view.rs off std::thread to gui::spawn. Settle the SLICE issues (`guard.py issues SLICE`): duplicate keys while pinned, disposed ListState under cold. Use probes until K4f lands, then switch to the FrameReport counts. Write the 16 failure-class tests in slice-plan.md red first. Apply the bridge rule and the threat model in AGENTS.md. Verdict on the tabs/select demos. Keep the numbers the GATE report needs: lines per component, build time, allocations per interaction, bench p95, verdict.
```

### K4f: devtools events and binding reasons (critical, beside SLICE, must land before K8)

```
/goal [guard:K4f r1] Follow docs/m10/k4f-sup-brief.md (run by hand, sup is removed). Inputs: docs/research-2026-11-27-k4f.md, docs/m10/k4f-test-plan.md, docs/m10/arch-k4f.md (corrections to the test plan), docs/m10/perf-k4f.md, decisions D048-D054. Capture the before measurement on the green K4GREEN tree before editing code. Check the identity precondition of D049 first (event id == Evidence.instance). Caps 512 structure + 128 bind per root per frame, exact counts past the cap, off = 0 allocations, on = 0 recording allocations after 2xLOG_FRAMES. Events per root ([Fresh] engine-local indexed by root id, D051); RENDERED/BINDINGS/DUPLICATES move per root; the reactive trace stays with RTRACE. A test with two windows on one UI thread (class 16), a cold check, a referee with deliberate faults, a stranded commit reported from its scope's PENDING bit (D053). Remove the dependency of devtools on the render counter (plan K4f).
```

## Step 3 (after L2 and SLICE)

### K6: typed context and parts on the slice (critical)

```
/goal [guard:K6 r1] K6 per the M11 row of docs/plan-2026-11-21.md: a part can only be made from the scope its parent hands over (SelectCx<T>), required things become required parameters (dialog title, label of an icon-only button), a thin generic shell over a non-generic core (trait Parts). Do it on the slice first (tabs, select), using L2's Lay (l.trigger, r.each). Include the wrong-family menu nesting note from K6a. Acceptance: compile-fail tests for misplaced parts; build time compared in pairs against the B0 tree (median CPU user <= +5%, binary size <= +5%, per the plan's method). Keep the numbers the GATE report needs.
```

### L3: Chrome comparison test for typed layout (critical)

```
/goal [guard:L3 r1] Build the comparison test per the L3 row of M12 and ADR-0027 section "L3", starting from crates/gui/tests/chrome_layout.rs and tests/common/oracle.rs as landed in a1d3d8d: one reader builds a CSS tree and a typed tree from each fixture in chrome_one_pass/. CSS vs Chrome within tolerance; typed vs Chrome except .typed (every box listed there must actually differ from Chrome); typed == flex() bit for bit only on the Exact domain with equivalent weights, over the fixtures plus seeded trees. Review the .typed lines added after ADR-0027 round 3 that nobody has reviewed.
```

## Step 4

### GATE: go/no-go before the families (critical)

```
/goal [guard:GATE r1] Produce the gate report docs/m10/gate-report.md for the slice (tabs, select, virtual-list page) built with the run-once model, K6 typed parts and L2's Lay together. Measure each against the legacy version of the same component, on the same machine and build, load below the CPU count: (1) lines of code per component and per demo, and what an author must write for a new part; (2) clean and incremental build time and binary size (K6's paired method); (3) allocations and binding runs per interaction (tab change, select open/close, scroll across a row boundary at 10k and 10M rows), steady frame = 0; (4) docs --bench p95 on the slice pages; (5) verdict score per demo against vega; (6) cold check: every scenario step matches, 0 differences; (7) every bridge-only defect met on the way, listed for K8. Then consult architect and performance-dx-lead for a go or no-go per contract. A no-go names the contract and goes back to the architect before any family starts. The product-manager records the outcome with guard.py decide.
```

## Step 5 (after GATE)

Six families, bottom-up (D069). Run a family's K7, then its S8, then the next family. tabs and select are done
in SLICE. The content family has no primitives, so it has S8 only.

### Family base

```
/goal [guard:K7-base r1] Port the primitives family "base" from tracked reads to closures, per the K7 row of docs/plan-2026-11-21.md. Files in crates/primitives/src: collection, roving, typeahead, selection, listbox, presence, popper, hover, keymap, direction, context, relation, filter, availability, label, separator, visually_hidden, aspect_ratio, avatar, progress. Every other family builds on these, so settle the shared contracts here: Members/roving order, typeahead timers owned by their scope, presence through the control nodes (K4d), popper positioning by node handle (arch-slice.md A2). Keep the Div decoration builders built once but drop their reliance on re-reading at each render. Acceptance: the wave C §3.1/§3.2 owner contract; behaviour tests and a11y snapshots unchanged; no tracked read left in a render path of these files; S6b review of the family.
```

```
/goal [guard:S8-base r1] Rewrite the shadcn family "base" in the run-once model (M11), typed layout (M12) and typed parts (K6), reading Design/Theme through defaults; clippy.toml bans the Color constructor. Files in crates/shadcn/src: button, button_group, badge, card, alert, avatar, label, separator, skeleton, spinner, kbd, empty, item, marker, shimmer, aspect_ratio, progress. The family owns its demos and tests. Fold in from docs/m10/backlog.md: CardDemo scores 52 against vega; avatar waits on overlay_border. Acceptance: primitives behaviour tests, a11y snapshot, shadcn tests, no demo scoring below crates/shadcn/verdict/baseline/vega.tsv, bench before/after like for like, 0 renders on a theme or scheme switch.
```

### Family form

```
/goal [guard:K7-form r1] Port the primitives family "form" from tracked reads to closures, per the K7 row of docs/plan-2026-11-21.md. Files in crates/primitives/src: checkbox, switch, radio_group, slider, toggle, toggle_group, number_field, number_format, input_otp, pin_input, tags_input, combobox, autocomplete, form, date, date_field, date_picker, time_field. Build on K7-base and on the select of the slice (combobox and autocomplete share its listbox and typeahead). Models go through Bind/use_model; a controlled value written by the parent updates only the bindings that read it. Keep the Div decoration builders built once. Acceptance: the wave C §3.1/§3.2 owner contract; behaviour tests and a11y snapshots unchanged; no tracked read left in a render path of these files; S6b review of the family.
```

```
/goal [guard:S8-form r1] Rewrite the shadcn family "form" in the run-once model (M11), typed layout (M12) and typed parts (K6), reading Design/Theme through defaults. Files in crates/shadcn/src: input, textarea, field, form, input_group, number_field, input_otp, pin_input, tags_input, checkbox, switch, radio_group, slider, native_select, combobox, toggle, toggle_group. The family owns its demos and tests. Fold in from docs/m10/backlog.md: checkbox look() makes 6 Interaction signals per render, make them once in setup. Acceptance: primitives behaviour tests, a11y snapshot, shadcn tests, no demo scoring below crates/shadcn/verdict/baseline/vega.tsv, bench before/after like for like, typing one character runs only the bindings of that field.
```

### Family overlay

```
/goal [guard:K7-overlay r1] Port the primitives family "overlay" from tracked reads to closures, per the K7 row of docs/plan-2026-11-21.md. Files in crates/primitives/src: dialog, alert_dialog, drawer, popover, hover_card, tooltip, toast. Content is a Deferred layer held by its declarer and open/close goes through presence (arch-slice.md A1, A3; ADR-0024 layer stack and focus scopes); focus returns as reka's getReturnFocusElement does. Fix drawer.rs frontmost_height() keeping a removed front drawer's height (docs/m10/backlog.md). Keep the Div decoration builders built once. Acceptance: the wave C §3.1/§3.2 owner contract; behaviour tests and a11y snapshots unchanged; close-then-reopen during an exit keeps the same instance; no tracked read left in a render path of these files; S6b review of the family.
```

```
/goal [guard:S8-overlay r1] Rewrite the shadcn family "overlay" in the run-once model (M11), typed layout (M12) and typed parts (K6), reading Design/Theme through defaults. Files in crates/shadcn/src: dialog, alert_dialog, sheet, drawer, popover, hover_card, tooltip, sonner. Required things are required parameters (a dialog's title). The family owns its demos and tests. Acceptance: primitives behaviour tests, a11y snapshot, shadcn tests, focus returns to the right element, no demo scoring below crates/shadcn/verdict/baseline/vega.tsv, bench before/after like for like, opening a tooltip, toast or dialog does not rewrite the whole frame.
```

### Family menu

```
/goal [guard:K7-menu r1] Port the primitives family "menu" from tracked reads to closures, per the K7 row of docs/plan-2026-11-21.md. Files in crates/primitives/src: menu, dropdown_menu, context_menu, menubar, navigation_menu, command, toolbar. All menus share menu.rs: port it first, then the four shells. Submenus are nested layers with their own focus scope; typeahead and roving come from K7-base. Carry the K6a note on wrong-family menu nesting into the typed parts. Keep the Div decoration builders built once. Acceptance: the wave C §3.1/§3.2 owner contract; behaviour tests and a11y snapshots unchanged; opening a submenu mounts only that submenu; no tracked read left in a render path of these files; S6b review of the family.
```

```
/goal [guard:S8-menu r1] Rewrite the shadcn family "menu" in the run-once model (M11), typed layout (M12) and typed parts (K6), reading Design/Theme through defaults. Files in crates/shadcn/src: dropdown_menu, context_menu, menubar, navigation_menu, command. Move command.rs:403 from virtual_list to virtual_each (`guard.py issues S8`). Fold in from docs/m10/backlog.md: the translucent-menu verdict page waits on backdrop. The family owns its demos and tests. Acceptance: primitives behaviour tests, a11y snapshot, shadcn tests, a part placed under the wrong menu family fails to compile, no demo scoring below crates/shadcn/verdict/baseline/vega.tsv, bench before/after like for like.
```

### Family data

```
/goal [guard:K7-data r1] Port the primitives family "data" from tracked reads to closures, per the K7 row of docs/plan-2026-11-21.md. Files in crates/primitives/src: accordion, collapsible, calendar, range_calendar, carousel, pagination, stepper, splitter, scroll_area, tree. Move tree.rs:604 and scroll_area.rs:512 from virtual_list to virtual_each (`guard.py issues S8`). Each calendar day stays its own instance; accordion and collapsible panels use presence with keep_mounted as tabs do in the slice. Keep the Div decoration builders built once. Acceptance: the wave C §3.1/§3.2 owner contract; behaviour tests and a11y snapshots unchanged; no tracked read left in a render path of these files; S6b review of the family.
```

```
/goal [guard:S8-data r1] Rewrite the shadcn family "data" in the run-once model (M11), typed layout (M12) and typed parts (K6), reading Design/Theme through defaults. Files in crates/shadcn/src: table, calendar, range_calendar, carousel, pagination, accordion, collapsible, sidebar, breadcrumb, stepper, resizable, scroll_area. Move table.rs:72 from virtual_list to virtual_each (`guard.py issues S8`). Fold in from docs/m10/backlog.md: table_row makes 6 Interaction signals per render (120k live signals, +190 MB), make them once in setup; resizable.rs:244 watch(new, old) passes the old min/max to set_constraints. The family owns its demos and tests. Acceptance: primitives behaviour tests, a11y snapshot, shadcn tests, no demo scoring below crates/shadcn/verdict/baseline/vega.tsv, stress table and bigtable before/after like for like, typing in one table cell stays within the plan §2 budget.
```

### Family content (S8 only, the last family)

```
/goal [guard:S8-content r1] Rewrite the shadcn family "content" in the run-once model (M11), typed layout (M12) and typed parts (K6), reading Design/Theme through defaults. Files in crates/shadcn/src: chart, code_block, message, message_scroller, bubble, attachment, questionnaire, trace. This family has no primitives of its own. Move message_scroller.rs:1043 from virtual_list to virtual_each (`guard.py issues S8`). Fold in from docs/m10/backlog.md: MessageScrollerDemo/Streaming wraps its first line earlier than Chrome (line-break width mismatch); remove the bubble.rs primary_tint workaround; FADE_REVEAL and motion defaults move to Design. The family owns its demos and tests. Acceptance: shadcn tests, a11y snapshot, no demo scoring below crates/shadcn/verdict/baseline/vega.tsv, bench before/after like for like, streaming a message runs only the bindings of the growing bubble. This is the last family: after it, no caller of the legacy path is left in shadcn or primitives, which unblocks K8.
```

### K5: fix Write::All, with K5C, P12 and the sticky origin (critical)

```
/goal [guard:K5 r1] Fix Write::All per the K5 row of M11. Producers: show/each/dynamic_view/virtual_each log Inserted/Removed/Moved. Consumers (K5C): the flat frame uses slots with a free list, paint order is separate from storage position (sum_tree.rs), access.rs goes through the patch path. Fold in the K4c sticky-origin issue (`guard.py issues K5`: f32 from an origin row, re-base past 2^16 px) and P12 (deep coordinates, D002/ADR-0033). Goal in plan §2: scrolling a virtual list across a row boundary visits only the incoming and outgoing rows and the parent whose child list changed, 0 unchanged siblings, the same at 10k and 10M rows; opening a tooltip/toast/menu does not rewrite the whole frame. Counters for child slots changed, parents updated, siblings visited. Make the windowed duplicate-key check incremental (D033).
```

### RTRACE: reactive trace per writing window (side)

```
/goal [guard:RTRACE r1] The reactive trace (reactive::take_trace, app.rs ~1197) is still drained thread-wide by whichever pipeline draws next (`guard.py issues RTRACE`, D051). Attribute each write to the owner window of the turn that wrote it (ADR-0034/0036, the reach gate knows the owner). Test: two windows on one UI thread, B's writes never appear in A's report (class 16); 0 allocations when off.
```

### V5, V7, V8 (side, when a lane is free)

```
/goal [guard:V5 r1] Measure time to first frame per pipeline label (V5 row of M14 in docs/plan-2026-11-21.md). Record the before numbers first. Then split path_compute.wgsl into 7 modules and build the pipelines in parallel. Measure a real cold start from a .app with its own bundle id. Acceptance: before and after numbers on the same machine and build, recorded in the plan; no pixel change (gui GPU tests and verdict on the path and chart demos).
```

```
/goal [guard:V7 r1] Build the Torin two-dirty-panels case (V7 row of M14): keep the two changing branches fixed while the number of clean siblings grows, and count visited entries, measured nodes and jobs separately; the counts must not grow with the clean siblings. Also test a panel whose size stays the same while its scrollable overflow changes, comparing bounds and overflow with a cold build. Add seeded random-tree tests aimed at the layout-cache bug families of Taffy and Zed (review §18.5 line 5) with proptest, and loom for the three-thread part. Extend the layout area's seeded generator with these cases.
```

```
/goal [guard:V8 r1] Count how often the window tracker's `whole` flag turns on, by the signal that caused it, and show it in devtools (V8 row of M14, review §6.4). Budget test: 0 for hover, typing and scrolling on the docs pages and the stress scenes. Each case that is not 0 today is either fixed at the read that causes it or filed with `guard.py issue` naming the signal.
```

## Step 6 (after the last S8 family)

### K8: delete the legacy path (critical)

```
/goal [guard:K8 r1] Delete the legacy path once the workspace has no callers, per the deletion list in the K8 row of docs/plan-2026-11-21.md (component::{render, Render, ...}, Element::Component, Part/PartProps, Why/Rendered, ...). Moving the gui tests, the docs app and stress is a separate step first. Settle every issue owned by K8 (`guard.py issues K8`): hidden kids rebuilt on every patch_children, motion::inert/leaving_copy, and the bridge-only defects recorded under the bridge rule. ADR-0013 becomes Superseded. Acceptance: cargo build --workspace --all-targets, every behaviour test, every M11 check.
```

### S9: VEGA constant, verdict >= 99 (critical)

```
/goal [guard:S9 r1] Bring vega to >= 99/100 against shadcn-vue in Chrome (S9 row, depends on S8 and S10). Continue from the floor S9A reached. Record each deliberate deviation in better.tsv. Raise floor.tsv in the same change.
```

### V6: re-measure the goal table

```
/goal [guard:V6 r1] Re-measure the goal table in plan §2 on a quiet machine and one real GPU per backend; keep the verdict baseline in the repo and run verdict locally (no CI gate, D102). Fill the "Today" column with the new numbers and mark which goals are met.
```

### V12: hot and cold reactive node split (side)

```
/goal [guard:V12 r1] Split the reactive Node into hot and cold parts, with a typed value store (review §15 item 11). Acceptance: bytes per node counted, stress table before/after.
```

### S14R: port rules and lints (side)

```
/goal [guard:S14R r1] Rewrite the port rules in crates/shadcn/README.md and AGENTS.md (replace "Classes translate one for one"). Close the S14R lint issues (`guard.py issues S14R`): closure-holding lint gaps; signal-cell allowlist keyed by ownership path.
```
