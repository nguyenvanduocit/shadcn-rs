# Issue re-verification, slice D (rows 525-624, status open), 2026-12-07

## Summary

91 open rows: FIXED 1, OBSOLETE 0, DUPLICATE 1, STILL-OPEN 67, UNSURE 22 (17 of them verdict-only STY-SERA rows).

Method: read-only; current code read at the cited lines; no build or test run. "UNSURE" names the single filtered test that settles it. Most rows are chatcn gaps that need an engine feature (still absent). Only one row is clearly fixed.

### Groups (several rows, one missing feature or one task)

- G1 gui Span interaction (hover, focus, anchor, text-range geometry, selection): 561, 584, 586, 588, 608. Span has only `on_click` (crates/gui/src/element.rs:778-863). One engine task: Span `on_hover` + focusable span + text-range geometry.
- G2 gui aria-busy and per-node lang: 589, 607 (607 also lists the span half of G1). Neither exists in gui (no busy or lang on Semantics).
- G3 gui key release / key repeat flag: 570, 595 (595 DUPLICATE of 570), 591 is the sibling window-level key handler.
- G4 gui WheelEvent has no modifiers (events.rs:101): 562, 585 (first clause).
- G5 gui file dialogs: 526 (save), 567 (open). No file dialog anywhere in gui or gui-display.
- G6 locale formatting service: 530, 568, 587 (entity_card), 582 (currency).
- G7 Sera text-transform and glyph rasterization (verdict-only, not checked by reading): 537, 538, 540, 544, 549 (case); 545, 548 (chevron and icon stroke); 533, 546 (secondary badge text); 541, 540 (checked radio ring).
- G8 duplicated chatcn helpers: 574 (follow/stick_to_bottom now written in 6 files: research_progress.rs:940, artifact_panel.rs:464, agent_lanes.rs:663, reasoning.rs:494, ansi_output.rs:718, dom_action_log), 605 (bind_setters! in 5 mod.rs files), 610 (Latest in 81 files), 611 (4 leftover show-dedup workarounds). One sweep task: "chatcn shared helpers".
- G9 windowed lists in chatcn: 575, 580, 581, 596, 600, 576 (576 is the gui side: virtual_list.rs:70 FIRST_VIEWPORT, :975).
- G10 scale/inspect: 603 (scale paints only), 604 (no subtree inspection API), 573 (shared-element transition), 571 (arc glide).
- G11 FOCUS-SELECTOR NITs: 606, 623 (same selector code; one cleanup commit).
- G12 app_builder untracked reads: 617, 618, 619, 620.

### Top 10 improvement candidates (value vs cost)

1. 559 Bind::eq ignores on_change (component.rs:375-384): stale handler after D220, repro exists. QUICK: compare `on_change` with Callback eq.
2. 615 resolve fixed (5cc1fd17: motion_check 10/10), and remove its blocking note from tools/check.sh gating. Zero cost.
3. 577 flaky window test: drive from a test clock (window.rs:3527-3536). QUICK, removes a check flake.
4. 579 export `gui::Selector` in lib.rs and regenerate docs/api/gui.txt. QUICK (owner CHECK-GREEN).
5. G8 sweep: 605 + 574 + 611 as one QUICK/MEDIUM chatcn task (one pub(crate) home for bind_setters!, stick_to_bottom, drop 4 workarounds); 610 as a separate mechanical MEDIUM.
6. 562 add `modifiers` to WheelEvent: QUICK, unblocks 585 Ctrl+scroll zoom and gives a true wheel zoom contract.
7. 541 + 533: Sera checked-radio border should be Foreground (radio_group.rs:~178-205 uses `colors.input`), secondary text-only badge should be muted-foreground in Sera (badge.rs:85). QUICK each, visible in verdict.
8. 590 Scenario click with modifiers (app.rs:3224 has no modifiers variant; `press` at :3338 does): QUICK, unlocks a test for span-annotator.
9. 618 + 623 + 624: db_schema_diagram.rs:1161 untracked columns read (QUICK), signal.rs:284 silent `try_borrow` skip (QUICK debug_assert), observe.rs:153,184 Instant::now to gui::clock (QUICK).
10. 564 + 598 + 599: shadcn slider aria label/value text (slider.rs only has `named`), leaderboard arrows via shadcn `use_direction` (exists), error-block Retry disabled state (data/parts.rs:703). Each QUICK accessibility fix.

### Less-confident calls

- 615 FIXED: commit message of 5cc1fd17 names this exact fault (7 of 8 motion walks after 7a6f0697) and says motion_check 10/10; I did not rerun `cargo test -p shadcn --example docs motion_check_overlay`. Settle with that single test.
- No row marked OBSOLETE.

## Table

| row | owner | class | verdict | improve | evidence | proposed action |
|---|---|---|---|---|---|---|
| 525 | CHATCN-B16 | minor | STILL-OPEN | PARK | no pinned-column/page-relative index in shadcn table.rs | keep |
| 526 | CHATCN-B16 | minor | STILL-OPEN | PARK | no file dialog in gui or gui-display (G5) | keep, group G5 |
| 528 | CHATCN-B17 | minor | UNSURE | MEDIUM | test at tests/it/observability.rs:703 (moved from older path); each at uptime_strip.rs:451; keyed each fixed since b0dafeba? | run `cargo test -p chatcn --test it uptime_strip_keeps_the_active_day` plain and `GUI_COLD_CHECK=1`; resolve fixed if green |
| 529 | CHATCN-B16 | minor | STILL-OPEN | PARK | shared Chart has no mark correspondence | keep |
| 530 | CHATCN-B16 | minor | STILL-OPEN | PARK | no locale service in gui/shadcn (G6) | keep, group G6 |
| 532 | STY-SERA | minor | UNSURE | PARK | verdict-only score 82.4 | run verdict on AccordionDemo sera to re-score |
| 533 | STY-SERA | minor | STILL-OPEN | QUICK | badge.rs:85 secondary text-only reads Foreground, pinned text-muted-foreground | task: Sera muted-foreground for text-only secondary badge |
| 534 | STY-SERA | minor | UNSURE | PARK | emoji paint | verdict BubbleReactionsDemo |
| 535 | STY-SERA | minor | UNSURE | PARK | calendar caption uppercase/outline | verdict CalendarYearAndMonthSelector |
| 536 | STY-SERA | minor | UNSURE | PARK | 98.5 residual | keep |
| 537 | STY-SERA | minor | UNSURE | MEDIUM | label.rs:171 test "uppercase standalone labels"; G7 | verdict Checkbox/Label/Field demos sera |
| 538 | STY-SERA | minor | UNSURE | QUICK | G7 case; React uses capitalize on outline button | verdict DrawerSides sera |
| 539 | STY-SERA | minor | UNSURE | PARK | resting underline on link button | verdict EmptyDemo |
| 540 | STY-SERA | minor | UNSURE | MEDIUM | G7 field_title typography | verdict FieldChoiceCardDemo |
| 541 | STY-SERA | minor | STILL-OPEN | QUICK | radio_group.rs:~190-200 checked ring uses colors.input, pinned data-checked:border-foreground | task: Sera checked dotted radio border = foreground |
| 542 | STY-SERA | minor | UNSURE | PARK | joined input-group frame | verdict InputWithButton |
| 543 | STY-SERA | minor | UNSURE | PARK | PinInput fallback differs in style | verdict PinInputDemo |
| 544 | STY-SERA | minor | UNSURE | MEDIUM | G7 prompt case | verdict Questionnaire demos |
| 545 | STY-SERA | minor | UNSURE | PARK | chevron stroke rasterization | keep |
| 546 | STY-SERA | minor | UNSURE | PARK | shares 533 | resolve with 533 then re-score |
| 547 | STY-SERA | minor | UNSURE | PARK | compact body spacing | keep |
| 548 | STY-SERA | minor | UNSURE | PARK | glyph rendering | keep |
| 549 | STY-SERA | minor | UNSURE | PARK | caption sizing | keep |
| 550 | CHATCN-B17 | minor | STILL-OPEN | PARK | observability/parts.rs:635-650 one-level rollup; product decision | keep |
| 551 | CHATCN-B17 | minor | STILL-OPEN | QUICK | latency_histogram.rs:123-150 sorted() per call | task: one Computed for sorted/scale/percentiles |
| 552 | CHATCN-B17 | minor | STILL-OPEN | QUICK | cost_explorer.rs:241 key "Other" | give folded row a distinct key |
| 553 | CHATCN-B17 | minor | STILL-OPEN | QUICK | log_tail.rs:505 lines.len() - max_lines | count unique ids |
| 554 | CHATCN-B17 | minor | STILL-OPEN | QUICK | latency_histogram.rs denominators | filter non-finite, say 50-row cap |
| 555 | CHATCN-B17 | minor | UNSURE | QUICK | uptime_strip.rs formats percent (no {:.2} literal found) | unit test uptime(99.996) text; floor if 100.00 |
| 556 | NSH-RESEARCH | long-term | STILL-OPEN | MEDIUM | no fractional-scale steady-frame harness found | task: MEASURE harness at 1.25/1.5/2.625 |
| 557 | NSH-RESEARCH | long-term | STILL-OPEN | MEDIUM | list-window referee for a11y not found | task: generator referee |
| 558 | NSH-RESEARCH | long-term | STILL-OPEN | MEDIUM | class 10 for lists, no generator move found | task: generator move |
| 559 | GUI-SHOW-DEDUP | systemic | STILL-OPEN | QUICK | component.rs:375-384 eq omits on_change | task: Bind::eq compares on_change (Callback eq = ptr_eq, D220) + regression test |
| 560 | GUI-SHOW-DEDUP | minor | UNSURE | DESIGN | pre-existing D037 hold hole; D241 filed GUI-COLD-SHOW | rerun the deleted repro (show+Effect on same signal) |
| 561 | CHATCN-B19 | minor | STILL-OPEN | DESIGN | Span only on_click (element.rs:863) | group G1 |
| 562 | CHATCN-B19 | minor | STILL-OPEN | QUICK | events.rs:101-112 WheelEvent no modifiers | task: add modifiers to WheelEvent |
| 563 | CHATCN-B19 | minor | STILL-OPEN | DESIGN | no FLIP for each; motion.rs has none for rows | park until move-transition ADR |
| 564 | CHATCN-B19 | minor | STILL-OPEN | QUICK | shadcn/src/slider.rs:100 only `named`; primitives slider default ValueRange | task: aria_label + value_text on slider |
| 565 | CHATCN-B19 | minor | STILL-OPEN | QUICK | style.rs:325 Cursor has Pointer, no Help | add Cursor::Help and map in gui-display |
| 566 | CHATCN-B18 | minor | STILL-OPEN | MEDIUM | no sort property in access.rs | task: aria-sort on ColumnHeader |
| 567 | CHATCN-B18 | long-term | STILL-OPEN | DESIGN | no file picker (G5) | group G5 |
| 568 | CHATCN-B18 | minor | STILL-OPEN | PARK | G6 | group G6 |
| 570 | CHATCN-B20 | long-term | STILL-OPEN | MEDIUM | KeyEvent (events.rs:230) has no up/repeat flag | task: key release event; resolves 595 |
| 571 | CHATCN-B20 | minor | STILL-OPEN | PARK | G10 | keep |
| 572 | CHATCN-B20 | minor | STILL-OPEN | PARK | no forced-colors in gui | keep |
| 573 | CHATCN-B20 | minor | STILL-OPEN | PARK | no shared-element transition | keep |
| 574 | CHATCN-B20 | minor | STILL-OPEN | QUICK | follow() in 6 files (G8) | task: one pub(crate) home |
| 575 | CHATCN-B20 | minor | STILL-OPEN | PARK | G9 | with 596 |
| 576 | CHATCN-B19 | minor | STILL-OPEN | MEDIUM | virtual_list.rs:70,975 FIRST_VIEWPORT used for fit lists | task: fit list windows by fit height |
| 577 | ENGINE-FAULT | minor | STILL-OPEN | QUICK | window.rs:3527-3536 Instant::now and 30 ms | test clock |
| 579 | ENGINE-COST | minor | STILL-OPEN | QUICK | lib.rs has no Selector re-export; docs/api/gui.txt shows gui::reactive::Selector | already CHECK-GREEN (D241); do it |
| 580 | CHATCN-B19 | minor | STILL-OPEN | MEDIUM | G9 | keep |
| 581 | CHATCN-B19 | minor | STILL-OPEN | PARK | G9 | keep |
| 582 | CHATCN-B19 | minor | STILL-OPEN | QUICK | chunking_config.rs:454 money(cents, sign) | add currency code prop |
| 583 | CHATCN-B19 | minor | STILL-OPEN | QUICK | ingestion_pipeline.rs:445-452 rejoins all failures | announce only new ones |
| 584 | CHATCN-B19 | minor | STILL-OPEN | PARK | G1 selection | keep |
| 585 | CHATCN-B19 | minor | STILL-OPEN | QUICK | wheel modifiers (G4) plus anchored zoom | after 562 |
| 586 | CHATCN-B19 | minor | STILL-OPEN | DESIGN | Span no on_hover (G1) | group G1 |
| 587 | CHATCN-B19 | minor | STILL-OPEN | PARK | NIT bundle | split into issues only when touched |
| 588 | CHATCN-B18 | long-term | STILL-OPEN | DESIGN | G1 text-range geometry | group G1 |
| 589 | CHATCN-B18 | minor | STILL-OPEN | MEDIUM | no aria-busy in gui (G2) | task: busy and lang on Semantics |
| 590 | CHATCN-B18 | minor | STILL-OPEN | QUICK | app.rs:3224 click has no modifiers; press(:3338) does | add click_with(modifiers) |
| 591 | CHATCN-B18 | minor | STILL-OPEN | DESIGN | no window-level key handler | keep |
| 592 | CHATCN-B18 | minor | STILL-OPEN | PARK | polish | keep |
| 593 | CHATCN-B18 | minor | STILL-OPEN | PARK | popover menus | keep |
| 595 | CHATCN-B20 | long-term | DUPLICATE | - | same fix as 570 (key release) | `resolve 595 superseded "dup of 570"` |
| 596 | CHATCN-B20 | minor | STILL-OPEN | MEDIUM | list/virtual_list.rs has no horizontal axis | task: horizontal list window (G9) |
| 597 | CHATCN-B18 | minor | STILL-OPEN | PARK | render_detail snapshot | keep |
| 598 | CHATCN-B18 | minor | STILL-OPEN | QUICK | gui::Direction and shadcn use_direction exist (slider.rs); leaderboard.rs does not read it | read use_direction, mirror arrows |
| 599 | CHATCN-B18 | minor | STILL-OPEN | QUICK | data/parts.rs:703-713 Retry hidden/shown only by can_retry, no disabled state | disable Retry when one-press held |
| 600 | CHATCN-B18 | long-term | STILL-OPEN | PARK | G9 | keep |
| 601 | CHATCN-B18 | minor | STILL-OPEN | QUICK | docs/failure-classes.md has no flattened-identity class | architect adds class 32+ (doc edit) |
| 602 | CHATCN-B18 | minor | STILL-OPEN | PARK | OnePress rule | keep |
| 603 | CHATCN-B21 | architectural | STILL-OPEN | DESIGN | styled.rs:232 scale paints only; device_switcher.rs uses .inert | G10, needs ADR |
| 604 | CHATCN-B21 | long-term | STILL-OPEN | DESIGN | gui/src/inspect.rs exposes change diffs, not a subtree walk | G10 |
| 605 | CHATCN-B21 | minor | STILL-OPEN | QUICK | bind_setters! in 5 mod.rs (G8) | move to lib-level macro |
| 606 | FOCUS-SELECTOR | minor | STILL-OPEN | QUICK | selector.rs:135-140 labeled passes owned=false, no detached | debug_assert or detached; add cold-only run |
| 607 | CHATCN-B22 | minor | STILL-OPEN | MEDIUM | no aria-busy or lang (G2, G1) | group G2 |
| 608 | CHATCN-B22 | minor | STILL-OPEN | DESIGN | G1 | group G1 |
| 609 | CHATCN-B22 | minor | STILL-OPEN | MEDIUM | deck_generator.rs:12 still a panel; gui now has image module (ImageSource, `image`) but no URL loading | task: draw Image slides from ImageSource prop |
| 610 | CHATCN-UNWORKAROUND | minor | STILL-OPEN | MEDIUM | Latest in 81 files; planning/mod.rs:31, agents/parts.rs:17 | mechanical sweep, check manual PartialEq impls first |
| 611 | CHATCN-UNWORKAROUND | minor | STILL-OPEN | QUICK | comments still at run_inbox.rs:299, takeover_banner.rs:374, background_run.rs:427, repo_map.rs:686 | use the Computed, drop comment |
| 615 | FORGE | systemic | FIXED | - | 5cc1fd17 (stand-in window ends without reading taken focus values; motion_check 10/10) | `resolve 615 fixed "5cc1fd17"` after rerunning motion_check_overlay |
| 617 | CHATCN-B21 | minor | UNSURE | PARK | G12 | test: change prop after mount |
| 618 | CHATCN-B21 | minor | STILL-OPEN | QUICK | db_schema_diagram.rs:1161 untrack columns | read tracked in a reactive header |
| 619 | CHATCN-B21 | minor | UNSURE | QUICK | theme_token_editor.rs:643-653 clamp, unknown not modeled | unit test an unparsable length |
| 620 | CHATCN-B21 | minor | UNSURE | QUICK | visual_style_panel.rs reset exists only per key | test element switch with uncontrolled edit |
| 621 | CHATCN-B21 | minor | STILL-OPEN | PARK | layers_panel.rs:976 F2 only, no double-click handler | keep |
| 622 | CHATCN-B21 | minor | STILL-OPEN | PARK | layers_panel.rs no edge auto-scroll during drag | keep |
| 623 | FOCUS-SELECTOR | minor | STILL-OPEN | QUICK | signal.rs:284 `try_borrow().ok()?` silent | debug_assert inside a check |
| 624 | TELEMETRY | minor | STILL-OPEN | QUICK | gui/src/observe.rs:153,184 Instant::now (file now in gui, not gui-telemetry) | use gui::clock; Drop join bound |
