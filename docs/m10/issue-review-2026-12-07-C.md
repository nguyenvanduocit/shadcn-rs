# Issue review 2026-12-07 C (rows 408-524, status open)

## Summary

Reviewed 90 open rows. DUPLICATE: 5, FIXED: 2, STILL-OPEN: 72, UNSURE: 11. OBSOLETE: 0.

Verification is by reading current code (no builds or tests run). STILL-OPEN rows rest on grep of the cited symbol; most missing-gui-feature rows are confirmed by absence in crates/gui/src.

### Groups (rows that are one missing feature)

- ARIA-BUSY: 411, 478 (part), 484. Add `aria_busy` to Div/Button (access.rs/element.rs).
- ARIA-SORT: 478 (part), 523. Add `aria_sort`.
- ARIA-KEYS: 451, 501 (+aria_controls). Add `aria_keyshortcuts`/`aria_controls`.
- SLIDER-NAME: 431, 476, 485 (477 related). primitives slider already has set_names (slider.rs:467); expose on shadcn slider; valuetext needs a gui setter.
- BLUR (blur filter on swapped node): 410, 420, 459, 507.
- DECOR (dotted/dashed/wavy text decoration, dashed border): 412, 481, 524.
- SMOOTH-SCROLL: 457, 503 (scroll.rs:361).
- SCALE-X: 424, 516 (Transform.scale uniform, style.rs:1752).
- KEY-UP: 506, 514 (key-up event, wheel modifiers).
- WEBVIEW: 423, 439, 441, 490.
- TZ (IANA zones): 430, 505.
- OSAPI: 418, 445, 449.
- FOLLOW-BOTTOM copies: 426 (now 5 copies).

### Top 10 improvement candidates (value vs cost)

1. 427 check_cold: panic!("{said}") instead of resume_unwind; failing cold tests print nothing today (QUICK, high debugging value).
2. 411/478/484 ARIA-BUSY: one gui setter closes three rows (MEDIUM, accessibility).
3. 431/476/485 SLIDER-NAME: expose SliderNames on shadcn slider (QUICK, closes 3 rows' name half).
4. 426 shared follow-bottom helper in chatcn (QUICK, 5 copies).
5. 415 answer_tabs uses agents::parts letter_tile/initial (QUICK, now possible).
6. 450 tooltip trigger adopts existing FocusHandle (QUICK, keyboard tooltip bug).
7. 478/523 ARIA-SORT with ARIA-BUSY in the same gui edit (MEDIUM).
8. 487 chart tokens in chatcn::theme (QUICK).
9. 483 select trigger FocusHandle + 422 radio item icon + 466 public per-line highlight + 419 toast velocity (each QUICK, shadcn local).
10. 457/503 smooth scroll_to (MEDIUM, closes 2 rows, visible UX).

### Less-confident FIXED rows

- 428 (voice_first_composer gone flag is clear but the cold-run log was not re-run).

## Rows

| row | owner | class | verdict | improve | evidence | proposed action |
|---|---|---|---|---|---|---|
| 408 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | scroll.rs:631 reveal still pub(crate); only on_reveal at :620 | task: public ScrollHandle::reveal(key, align) (keep; closes the jump gap) |
| 409 | POST-RELEASE | minor | STILL-OPEN | PARK | no text-range rect animation in gui | keep open |
| 410 | POST-RELEASE | minor | STILL-OPEN | PARK | no grid-rows anim, no blur filter (group BLUR) | keep; group BLUR |
| 411 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | access.rs/element.rs: no aria_busy setter (list of aria_* lacks it) | group ARIA-BUSY: one gui setter closes 411, 478(part), 484 |
| 412 | POST-RELEASE | minor | STILL-OPEN | PARK | no dotted/wavy decoration in gui text (group DECOR) | keep; group DECOR |
| 413 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | spans take no focus/hover | keep open |
| 414 | POST-RELEASE | minor | STILL-OPEN | PARK | answer_tabs.rs still uses cite: links | keep open |
| 415 | POST-RELEASE | minor | STILL-OPEN | QUICK | agents/parts.rs:291,307 now pub(crate) (B06 done); answer_tabs.rs:1055,1064 still local copies | task: delete answer_tabs copies, import agents::parts::{initial,letter_tile} |
| 416 | POST-RELEASE | minor | STILL-OPEN | QUICK | shadcn/src/hover_card.rs has no trigger-focus option; low_confidence.rs:20 uses primitives | task: expose trigger focus handle on shadcn hover_card (UNVERIFIED beyond API list) |
| 417 | POST-RELEASE | minor | UNSURE | MEDIUM | events.rs:151 DragEvent x/y; not re-verified for translated nodes | UNSURE: filtered scenario test dragging a node with translate_x bound to drag, assert End x == pointer x |
| 418 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | no notification/window-hidden API in gui (gpu/mod.rs, compositor only) | keep; group OSAPI (418,445,449) |
| 419 | POST-RELEASE | minor | STILL-OPEN | QUICK | primitives/src/toast.rs:74 SWIPE_THRESHOLD=50, no velocity rule | task: 45 px or velocity flick in toast swipe |
| 420 | POST-RELEASE | minor | STILL-OPEN | PARK | no blur filter (group BLUR) | keep; group BLUR |
| 421 | POST-RELEASE | minor | STILL-OPEN | PARK | menu.rs keyboard open; not re-verified | keep open |
| 422 | POST-RELEASE | minor | STILL-OPEN | QUICK | shadcn/dropdown_menu.rs:951 menu_radio_item(label,value,disabled) has no icon param | task: leading-icon slot on radio item |
| 423 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | no webview in gui | group WEBVIEW (423,439,441,490) |
| 424 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | style.rs:1752 Transform.scale uniform only | group SCALE-X (424,516): add scale_x/scale_y to Transform |
| 425 | POST-RELEASE | minor | STILL-OPEN | PARK | no cqw units (grep empty) | keep open |
| 426 | POST-RELEASE | minor | STILL-OPEN | QUICK | follow() copied 5x: research_progress.rs:940, artifact_panel.rs:464, reasoning.rs:494, ansi_output.rs:718, agent_lanes.rs:663 | task: one shared chatcn follow-bottom helper (grow to 5 copies since filing) |
| 427 | POST-RELEASE | minor | STILL-OPEN | QUICK | app.rs:1401 resume_unwind(Box::new(said)) still skips panic hook | task: panic!("{said}") (or panic_any after printing) in check_cold |
| 428 | POST-RELEASE | minor | FIXED | - | voice_first_composer.rs:431-447 gone flag guards tick; timer cancelled | resolve 428 fixed "tick guarded by a gone flag, timer cancelled on cleanup (voice_first_composer.rs:431-455)" |
| 430 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | no IANA tz in gui::clock (group TZ) | group TZ (430,505) |
| 431 | POST-RELEASE | minor | STILL-OPEN | QUICK | primitives/slider.rs:467 set_names exists; shadcn/slider.rs exposes only named() (inspection name) | group SLIDER-NAME (431,476,485): expose SliderNames on shadcn slider; valuetext needs gui setter |
| 432 | POST-RELEASE | minor | UNSURE | MEDIUM | compare_responses.rs:495 workaround still present; engine bug untested | UNSURE: remove dynamic_view key and run review_r1::compare_responses_stacked_view_keeps_the_response_shown_after_a_reorder with GUI_COLD_CHECK=1; if it fails file as engine-lane layout bug |
| 439 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | no web engine | group WEBVIEW |
| 440 | POST-RELEASE | long-term | STILL-OPEN | PARK | by design: JSX subset (documented limit) | resolve 440 superseded "documented limit of jsx-preview, no engine path" or keep as PARK |
| 441 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | no web engine | group WEBVIEW |
| 442 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | style.rs:208 Position only Relative/Absolute | keep; needs top-layer decision (architect) |
| 443 | POST-RELEASE | minor | STILL-OPEN | PARK | dropdown_menu rows fixed at build; dynamic_view workaround is fine | keep open |
| 444 | POST-RELEASE | minor | STILL-OPEN | PARK | Splitter indices fixed at register | keep open |
| 445 | POST-RELEASE | minor | STILL-OPEN | PARK | no save-file API; caller callback is acceptable | group OSAPI |
| 446 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | no double-click event; only window/decoration.rs; resizable.rs:35 timed from clicks | task: gui click_count on ClickEvent |
| 447 | POST-RELEASE | minor | STILL-OPEN | QUICK | chatcn/src/stream.rs:373 ChatcnStream no speed | task: speed factor on mock transport (low value) |
| 448 | POST-RELEASE | minor | STILL-OPEN | QUICK | primitives/splitter.rs:626,1298 on_expand fires at first layout | task: skip first-layout notify in Splitter |
| 449 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | no open_url in gui (grep empty) | group OSAPI: gui::open_url via gui-display boundary |
| 450 | POST-RELEASE | minor | STILL-OPEN | QUICK | primitives/tooltip.rs:576 .track_focus(self.trigger) still replaces handle | task: tooltip trigger adopts existing FocusHandle |
| 451 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | no aria_controls/aria_keyshortcuts setters | group ARIA-KEYS (451,501) plus aria_controls |
| 453 | POST-RELEASE | minor | UNSURE | MEDIUM | ansi_output.rs:716-731 follow lets go on scroll up internally, but terminal.rs follow Bind not wired to it; no Latest pill | UNSURE: scenario scroll terminal up, assert follow model false |
| 455 | POST-RELEASE | minor | UNSURE | MEDIUM | not reproduced | UNSURE: filtered text test with a span of different size/case, compare hit/caret geometry to shaped runs |
| 457 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | scroll.rs:361 scroll_to jumps | group SMOOTH-SCROLL (457,503): animated scroll_to_smooth |
| 458 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | no undo stack for TextEdit::insert | keep open |
| 459 | POST-RELEASE | minor | STILL-OPEN | PARK | no blur filter | group BLUR |
| 460 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | text_spans takes no children (element.rs:2643,2476) | keep open |
| 461 | POST-RELEASE | minor | STILL-OPEN | PARK | ReportBlock must be Eq; design choice | keep open |
| 464 | POST-RELEASE | minor | UNSURE | PARK | verdict floor; same bytes before/after D203 | UNSURE: rerun verdict on MessageScrollerPreviousContextDemo Vega; else lower floor with note |
| 466 | POST-RELEASE | minor | STILL-OPEN | QUICK | code_block/highlighter.rs:96-122 Tokenizer pub(super) | task: pub per-line highlight fn |
| 467 | POST-RELEASE | systemic | STILL-OPEN | PARK | 11 floor misses documented, floors retained | keep open |
| 468 | POST-RELEASE | minor | UNSURE | PARK | Luma AvatarDemo count colour; needs verdict | UNSURE: dump avatar_group count text style |
| 469 | POST-RELEASE | minor | STILL-OPEN | PARK | Luma ComboboxTimezone trigger; needs verdict | keep open |
| 471 | POST-RELEASE | minor | FIXED | - | chatcn/src/code/diff.rs:513-537 split_inclusive keeps \r\n byte for byte | resolve 471 fixed "line endings kept per line (diff.rs:513-537, B10)" |
| 473 | POST-RELEASE | architectural | STILL-OPEN | DESIGN | API-REVIEW architectural | keep (architect) |
| 474 | POST-RELEASE | systemic | STILL-OPEN | DESIGN | API-REVIEW | keep (architect) |
| 475 | POST-RELEASE | architectural | STILL-OPEN | DESIGN | API-REVIEW; text_bound still at element.rs | keep (architect) |
| 476 | POST-RELEASE | minor | DUPLICATE | QUICK | as 431; valuetext needs gui setter | DUPLICATE of 431 (group SLIDER-NAME) |
| 477 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | slider single linear step | keep; or caller maps log scale outside slider |
| 478 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | no aria_busy/aria_sort | group ARIA-BUSY + ARIA-SORT |
| 479 | POST-RELEASE | minor | UNSURE | MEDIUM | clipboard.rs:43 paste reads field::replay::read_paste, so a replay source exists | UNSURE: scenario feeding replay paste into api-key-input; may be FIXED |
| 480 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | caret colour and scroll offset private in edit.rs | keep open |
| 481 | POST-RELEASE | minor | STILL-OPEN | PARK | no dashed border/dotted underline | group DECOR |
| 482 | POST-RELEASE | minor | STILL-OPEN | PARK | span cannot be a button for AT | keep open |
| 483 | POST-RELEASE | minor | STILL-OPEN | QUICK | shadcn/select.rs:793 per-item FocusHandle only; no trigger focus option | task: select().track_focus(handle) |
| 484 | POST-RELEASE | long-term | STILL-OPEN | MEDIUM | no aria_busy | group ARIA-BUSY |
| 485 | POST-RELEASE | minor | DUPLICATE | QUICK | as 431 | DUPLICATE of 431 (group SLIDER-NAME) |
| 486 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | no sticky positioning | keep open |
| 487 | POST-RELEASE | minor | STILL-OPEN | QUICK | chatcn generative_ui/parts.rs:279 CHART const; theme.rs has no chart tokens | task: chart-1..6 in chatcn::theme |
| 488 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | element.rs:957 InputType Text|Password only | keep (post-release) |
| 489 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | no tile layer | keep open |
| 490 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | no web content | group WEBVIEW |
| 491 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | no error boundary primitive in gui | keep (engine lane, threat model) |
| 492 | POST-RELEASE | minor | STILL-OPEN | PARK | Rhea duration-200 on two readers | keep open |
| 493 | POST-RELEASE | minor | UNSURE | MEDIUM | Interaction (interact.rs:61) read in show before mount; D220 dedup does not address it | UNSURE: filtered test reading Interaction in show() before mount |
| 494 | POST-RELEASE | minor | UNSURE | MEDIUM | no evidence either way; access.rs shows names from aria_label only | UNSURE: scenario reading a11y name of button(text("Stop")) without aria_label |
| 496 | POST-RELEASE | minor | UNSURE | MEDIUM | clock.rs:504 advance_to runs timers it schedules, but an effect-driven re-arm needs settle between ticks | UNSURE: Scenario.wait(3s) over a watch-driven 1s ticker (code.rs steps 1000ms) |
| 499 | POST-RELEASE | minor | STILL-OPEN | PARK | 44 floor misses historical; row already reopened | keep open |
| 501 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | no aria_keyshortcuts | group ARIA-KEYS |
| 502 | POST-RELEASE | minor | STILL-OPEN | PARK | image.rs has grayscale for glyphs, not images; unverified | keep open |
| 503 | POST-RELEASE | minor | DUPLICATE | MEDIUM | scroll.rs:361 | DUPLICATE of 457 (group SMOOTH-SCROLL) |
| 504 | POST-RELEASE | minor | STILL-OPEN | PARK | no coarse pointer query | keep open |
| 505 | POST-RELEASE | long-term | DUPLICATE | DESIGN | no IANA zones | DUPLICATE of 430 (group TZ) |
| 506 | POST-RELEASE | long-term | STILL-OPEN | MEDIUM | no key-up event (on_key_down only) | group KEY-UP (506,514): on_key_up + modifiers on WheelEvent |
| 507 | POST-RELEASE | minor | STILL-OPEN | PARK | no blur filter | group BLUR |
| 508 | POST-RELEASE | minor | STILL-OPEN | PARK | no locale number formatting | keep open |
| 509 | CHATCN | minor | STILL-OPEN | PARK | reactive/effect.rs:98-110 watch filters equal by design; closed at cap D208 | resolve 509 superseded "by-design equality filter; caller revision is the fix" or keep |
| 510 | POST-RELEASE | minor | STILL-OPEN | PARK | 1 px spinner height; needs verdict | keep open |
| 511 | POST-RELEASE | minor | UNSURE | MEDIUM | focus-leaves-toolbar on disable; not reproduced | UNSURE: run quick_replies_a_pick_disabled_through_props_is_not_sent variant with Cmd+Enter |
| 514 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | events.rs:101 WheelEvent has no modifiers; no key-up | group KEY-UP |
| 516 | POST-RELEASE | minor | DUPLICATE | MEDIUM | style.rs:1752 uniform scale | DUPLICATE of 424 (group SCALE-X) |
| 517 | POST-RELEASE | minor | STILL-OPEN | PARK | 0.1 floor trade-off | keep open |
| 523 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | no aria_sort | group ARIA-SORT with 478 |
| 524 | POST-RELEASE | minor | STILL-OPEN | PARK | no wavy underline | group DECOR |
