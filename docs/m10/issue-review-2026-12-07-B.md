# Issue review 2026-12-07 B: open rows 273-406

Read-only check of each open row against the tree at e6e0f962. Nothing was built or run. Verdict scores come from
`crates/shadcn/verdict/baseline/<style>.tsv`. The mira baseline has not changed since f9acbbff (2026-12-04), so
the STY-MIRA scores are the ones these rows were filed with.

## Summary

90 open rows: FIXED 2, OBSOLETE 0, DUPLICATE 11, STILL-OPEN 74, UNSURE 3.

Most STILL-OPEN rows are POST-RELEASE feature gaps (platform I/O, a11y fields, blur, sticky, dashed border) or
STY-MIRA verdict residues. Some rows rest on a gui gap that no longer exists. The visible behaviour is still
wrong, but the fix is now local to chatcn or shadcn:
- 275/341: `gui::focus::modality()` exists (focus.rs:1211).
- 302: `Interaction::focus_within` exists (interact.rs:478); chatcn already uses the pattern at composer/attachment.rs:560.
- 307: `Text::child` places an element inline in a paragraph (element.rs:2501).
- 338: `Positioning::Fill` covers the whole window (element.rs:1089).
- 373: the primitives hover card already opens on focus, after its open delay (hover_card.rs:179).

The verdict rows across styles show three demos that are low in every style, not only in mira: charts, the
InputOTP form card, and the stepper and native-select forms.

### Ten best candidates (value against cost)

1. **367** CHECK-GREEN, QUICK: add `CapturedValue`, `FixedWrite` (gui value.rs:1112,1121) and `Marker` (shadcn code_block.rs:250) to `ALLOWED` in crates/gui/tests/kept_closures.rs, each with the PURE reason. The check fails until then.
2. **368** CHECK-GREEN, QUICK: `cargo update -p pin-project-lite`. Cargo.lock:2867 still pins the yanked 0.2.17, and deny.toml:6 sets `yanked = "deny"`.
3. **312** QUICK: crates/shadcn/verdict/package.json pins `lucide-react ^0.474` (line 55) against `@lucide/vue ^1.77` (line 27) and the native set. Align them and rerun the affected pages. This clears the glyph part of 391, 393, 406 and about 21 component rows in every style.
4. **389** MEDIUM: ChartDemo and ChartBarDemo score 0.0 in all 8 styles. Recharts category bands plus a rounded y domain in `Geometry::new`; the radius part is 362.
5. **397** MEDIUM: InputOTPFormDemo scores 0.0 in vega, nova, lyra, luma, rhea, sera and mira, but 95.2 in maia. The fit-content card hits its 448 px cap; maia shows the fix exists.
6. **396** MEDIUM: StepperForm scores 38-63 and NativeSelectFormDemo 57-83 in every style. Fix the form stack's vertical spacing once for all styles.
7. **383** QUICK, behaviour bug: in primitives hover_card.rs, `request_open` (line 226) queues an open, and an outside write of the model does not cancel it; only `set_open` (line 206) cancels. Fix: a watch on model writes that cancels `opening`, plus a test.
8. **384** GUI-COLD-SHOW, MEDIUM, engine correctness: a `show()` that reads `focus_visible` trips the cold referee. Settle first with a filtered scenario (click, then ArrowDown, under `GUI_COLD_CHECK=1`); the focus selector (7a6f0697) may have changed this.
9. **275 (+341)** QUICK: shadcn popover and dropdown_menu skip their enter animation when `gui::focus::modality() == Keyboard` at open. primitives already reads modality (menu.rs:184).
10. **299 (+340), 273, 385-lang** QUICK/MEDIUM, one a11y change: add `busy`, `keyboard_shortcut` and `language` to `Semantics` (element.rs:465) and map them to accesskit.

Next cheapest after these (QUICK, local): 276 popover `side_offset` setter, 344 `MenuEntry::aria_label`, 338
drop-zone-page through `deferred(Positioning::Fill)`, 302 hover/focus-within reveal in chatcn table and code
block, 386/387/401 mira design sizes, 280 three Lucide icons into gui.

Less confident: 291 FIXED rests on baseline scores (vega-drops.tsv itself was not regenerated). 308 FIXED rests
on the baseline scores, not on re-measured pixel gaps.

## Rows

| row | owner | class | verdict | improve | evidence | proposed action |
|---|---|---|---|---|---|---|
| 273 | POST-RELEASE | minor | STILL-OPEN | QUICK | Semantics element.rs:465 has no shortcut field | task: a11y fields busy/keyshortcuts/lang (with 299, 385) |
| 274 | POST-RELEASE | minor | STILL-OPEN | PARK | style.rs:818 Filter = Brightness, Grayscale only (Backdrop blur exists, element blur does not) | keep; canonical blur row |
| 275 | POST-RELEASE | minor | STILL-OPEN | QUICK | gui::focus::modality() focus.rs:1211 exists; shadcn popover/menu ignore it | task: skip enter animation when modality is Keyboard at open |
| 276 | POST-RELEASE | minor | STILL-OPEN | QUICK | shadcn popover.rs:107 `side_offset(4.0)` hardcoded | task: `PopoverPanel::side_offset(f32)` |
| 277 | POST-RELEASE | minor | STILL-OPEN | QUICK | dialog.rs:429 `overlay_ms: None`; tint is theme-wide design.colors().backdrop (dialog.rs:453) | task: per-dialog overlay look (tint, in/out ms) |
| 278 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | gui motion.rs:1218 `finite_still = reduced` freezes every finite animation | keep (architect: fades-only policy) |
| 280 | POST-RELEASE | minor | STILL-OPEN | QUICK | gui icon.rs has no ban/hand/wrench; chatcn icons.rs:24-28 + assets/icons/lucide | task: move 3 SVGs to gui set, drop chatcn copies |
| 289 | POST-RELEASE | long-term | STILL-OPEN | PARK | react/missing.tsv still 261 rows | keep |
| 290 | POST-RELEASE | architectural | STILL-OPEN | DESIGN | table.rs:100/219 grid per row; columns.rs unchanged since 3f1c4f67 | keep; canonical for 404 |
| 291 | POST-RELEASE | systemic | FIXED | - | 8697936b rewrote 134/164 fixtures to React; vega mean 69.67 -> floor 88; baseline/vega.tsv has 11 demos <70 (accordion 99.0, command 98.0), each owned by 389/396/397/400/404 | `resolve 291 fixed "8697936b aligned fixtures; residues owned by 389,396,397,400,404"` |
| 292 | POST-RELEASE | systemic | UNSURE | MEDIUM | compositor/replay.rs and field/replay.rs still present; a83f1365 (GUI-PRESENT) touched replay since | repro: field_submission with waits after focus and commit, cold, 12 runs |
| 294 | POST-RELEASE | long-term | STILL-OPEN | PARK | math layout engine absent | keep |
| 295 | POST-RELEASE | long-term | STILL-OPEN | PARK | mermaid subset only | keep |
| 296 | POST-RELEASE | minor | STILL-OPEN | PARK | no open-URL in gui or gui-display | keep (OS boundary) |
| 297 | POST-RELEASE | minor | DUPLICATE | - | same Filter blur gap as 274 | `resolve 297 superseded "dup of 274"` |
| 298 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | paint.rs:2938 Content::Image has no fit; always covers its bounds | task: image fit (cover/contain) in paint and GPU UVs |
| 299 | POST-RELEASE | minor | STILL-OPEN | QUICK | Semantics element.rs:465 has no busy | keep; canonical for 340 |
| 300 | POST-RELEASE | minor | STILL-OPEN | DESIGN | no sticky in gui (grep) | keep; canonical for 366 |
| 301 | POST-RELEASE | minor | UNSURE | QUICK | text/mod.rs:730 sets OverflowWrap::BreakWord on all text (since 61dfc5f2); overflow likely only in min-content sizing | repro: 200-char token in inline code inside a flex row; then expose `Anywhere` |
| 302 | POST-RELEASE | minor | STILL-OPEN | QUICK | gui gap gone: Interaction hovered/focus_within (interact.rs:478), pattern in chatcn composer/attachment.rs:560; content/table.rs and code_block.rs still always show actions | rehome to CHATCN: "reveal table/code-block actions on hover/focus-within" |
| 303 | POST-RELEASE | minor | DUPLICATE | - | same span focus gap as 347 | `resolve 303 superseded "dup of 347"` |
| 304 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | shadcn code_block.rs:615 `wrap: bool` read at build | task: bound `wrap` value in shadcn code_block |
| 305 | POST-RELEASE | minor | STILL-OPEN | PARK | content/glyphs.rs still exists; there are now 15 per-category glyphs.rs | keep as the one "consolidate chatcn glyphs into crate::icons" row |
| 306 | POST-RELEASE | minor | STILL-OPEN | PARK | no end-of-text anchor | keep |
| 307 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | premise "spans cannot host elements" is answered by Text::child atomic inline, element.rs:2501 (194cdfae) | rehome to CHATCN: markdown inline math via Text::child |
| 308 | POST-RELEASE | systemic | FIXED | - | baseline/vega.tsv FieldDemo 98.6, ToggleGroupDemo and ToggleGroupDisabledDemo 100.0 | `resolve 308 fixed "vega baseline Field 98.6, ToggleGroup 100 (8697936b)"` |
| 311 | POST-RELEASE | architectural | STILL-OPEN | DESIGN | no inline-size containment in Style; nova 15.7, lyra 0.0, mira 0.0 MessageScrollerAnimation | keep (engine contract) |
| 312 | POST-RELEASE | systemic | STILL-OPEN | QUICK | verdict/package.json:55 lucide-react ^0.474 vs :27 @lucide/vue ^1.77 | task: one Lucide version both sides, rerun affected pages |
| 313 | POST-RELEASE | minor | STILL-OPEN | PARK | verdict metric quirk (ink-union denominator) | keep |
| 314 | POST-RELEASE | systemic | STILL-OPEN | MEDIUM | wrapping path unchanged; TerminalError/TestResults below 100 in baselines | task: monospace break selection vs Blink |
| 315 | POST-RELEASE | minor | DUPLICATE | - | same glyph move as 305 (planning/glyphs.rs) | `resolve 315 superseded "dup of 305"` |
| 317 | POST-RELEASE | long-term | STILL-OPEN | MEDIUM | events.rs:101 WheelEvent has no modifiers; engine tracks them (input_log.rs:1660); no pinch event | task (engine lane): modifiers on WheelEvent, then pinch |
| 318 | POST-RELEASE | minor | STILL-OPEN | QUICK | planning/context_meter.rs:353 still two half discs | task: overlap the halves by 0.5 px |
| 335 | POST-RELEASE | long-term | STILL-OPEN | PARK | no file-drop/dialog/clipboard-image in gui window.rs | keep |
| 336 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | no border style in Style; dashed paths exist (figure.rs:437) | keep; canonical for 339 |
| 337 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | Modality focus.rs:1033 is Keyboard/Pointer only; PointerKind only on events (layer.rs:35) | task: reactive last pointer kind next to MODALITY |
| 338 | POST-RELEASE | minor | STILL-OPEN | QUICK | gui has Positioning::Fill (element.rs:1089, used by dialog.rs:518); drop_zone.rs:164 does not use it | rehome to CHATCN: wrap drop_zone_page in deferred(Fill) |
| 339 | POST-RELEASE | minor | DUPLICATE | - | same dashed border gap as 336 | `resolve 339 superseded "dup of 336"` |
| 340 | POST-RELEASE | minor | DUPLICATE | - | same aria-busy gap as 299 | `resolve 340 superseded "dup of 299"` |
| 341 | POST-RELEASE | minor | DUPLICATE | - | same keyboard-open gap as 275 | `resolve 341 superseded "dup of 275"` |
| 342 | POST-RELEASE | long-term | DUPLICATE | - | same swap as 374; B05 has landed, message_parts.rs:415,454 still private | `resolve 342 superseded "dup of 374"` |
| 343 | POST-RELEASE | minor | DUPLICATE | - | same glyph move as 305 | `resolve 343 superseded "dup of 305"` |
| 344 | POST-RELEASE | minor | STILL-OPEN | QUICK | dropdown_menu.rs:611 MenuEntry has no aria_label (Div::aria_label element.rs:1776 exists) | task: `MenuEntry::aria_label` setting its node |
| 345 | POST-RELEASE | long-term | STILL-OPEN | DESIGN | no fault boundary API in gui | keep (architect) |
| 346 | POST-RELEASE | minor | STILL-OPEN | PARK | conversation.rs:100 is_far still reads geometry through visibility() | keep |
| 347 | POST-RELEASE | minor | STILL-OPEN | DESIGN | Span element.rs:778 carries only click listeners | keep; canonical for 303 |
| 348 | POST-RELEASE | minor | STILL-OPEN | PARK | ScrollHandle::scroll_to (scroll.rs:361) needs the handle; no nearest-scroller delta | keep |
| 349 | POST-RELEASE | minor | STILL-OPEN | PARK | no scroll snap | keep |
| 353 | POST-RELEASE | minor | STILL-OPEN | PARK | no screen capture or pixel crop | keep |
| 354 | POST-RELEASE | long-term | STILL-OPEN | PARK | no audio capture | keep |
| 355 | POST-RELEASE | minor | STILL-OPEN | PARK | no tz database | keep |
| 362 | POST-RELEASE | architectural | STILL-OPEN | MEDIUM | chunk/plot.rs:554 radius rounds far corners only, as a fixed f32 | task (engine lane): tracked all-corner radii |
| 363 | POST-RELEASE | architectural | STILL-OPEN | DESIGN | no content inset in ListState | keep (engine contract) |
| 365 | POST-RELEASE | long-term | STILL-OPEN | PARK | no selectable static text | keep |
| 366 | POST-RELEASE | minor | DUPLICATE | - | same sticky gap as 300 | `resolve 366 superseded "dup of 300"` |
| 367 | CHECK-GREEN | minor | STILL-OPEN | QUICK | value.rs:1112,1121 and code_block.rs:250 not in kept_closures.rs ALLOWED | task: add 3 ALLOWED entries |
| 368 | CHECK-GREEN | minor | STILL-OPEN | QUICK | Cargo.lock:2867 pin-project-lite 0.2.17; deny.toml:6 yanked=deny | task: `cargo update -p pin-project-lite` |
| 369 | POST-RELEASE | long-term | STILL-OPEN | PARK | no audio backend | keep |
| 371 | POST-RELEASE | minor | STILL-OPEN | PARK | tool_search_code.rs:145 reads is_regex, no engine | keep |
| 372 | POST-RELEASE | minor | STILL-OPEN | PARK | no per-line height easing | keep |
| 373 | POST-RELEASE | minor | STILL-OPEN | QUICK | premise stale: primitives hover_card.rs:179-191 opens on focus after open_delay; chatcn citation.rs:187 still watches focus to open at once | task: focus-open delay option on hover_card, drop the citation watch |
| 374 | CHATCN | long-term | STILL-OPEN | MEDIUM | message_parts.rs:415 source_chip, :454 reasoning still private | keep; canonical for 342 |
| 375 | POST-RELEASE | minor | STILL-OPEN | PARK | no save dialog or print | keep |
| 376 | POST-RELEASE | minor | STILL-OPEN | QUICK | ansi_output has no frameless option; tool_bash.rs:227 | rehome to CHATCN: frameless ansi_output |
| 378 | POST-RELEASE | minor | STILL-OPEN | PARK | NIT, sub-pixel baseline rounding | keep or close as NIT |
| 381 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | no public range-to-rects query on a field | keep |
| 383 | POST-RELEASE | minor | STILL-OPEN | QUICK | hover_card.rs:226 queued open; only set_open (:206) cancels; no watch on model writes; file unchanged since de8e7d21 | task: model write cancels pending open, plus test |
| 384 | GUI-COLD-SHOW | minor | UNSURE | MEDIUM | focus became an engine selector after filing (7a6f0697); not re-run | repro: show(focus_visible) + click + ArrowDown under GUI_COLD_CHECK=1 |
| 385 | POST-RELEASE | minor | STILL-OPEN | QUICK | lang missing from Semantics; blur part is dup of 274 | narrow to lang; join the a11y fields task |
| 386 | POST-RELEASE | minor | STILL-OPEN | QUICK | alert.rs:29 icon column fixed 16.0; mira-only (100 elsewhere) | task: icon column size as a design field |
| 387 | POST-RELEASE | minor | STILL-OPEN | QUICK | breadcrumb.rs:142,145 fixed 20/16; mira-only | task: ellipsis sizes as a design field |
| 388 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | CalendarPersian 70-81 in every style: digit shaping is cross-style | task: localized digit shaping (all styles) |
| 389 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | ChartDemo/ChartBarDemo 0.0 in all 8 baselines; chart unchanged since 78788c46 | task: Recharts band x + nice y domain |
| 390 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | CodeBlockMarkdown 80.1 mira-only (99.9 vega); long lines dup 314 | narrow to CodeBlockMarkdown in mira |
| 391 | POST-RELEASE | minor | DUPLICATE | - | the row itself sends its parts to #312 glyphs and #378 baseline | `resolve 391 superseded "dup of 312/378"` |
| 392 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | ButtonGroupWithInput 85.0 and Combobox 87.6 in mira (vega 94/92) | keep |
| 393 | POST-RELEASE | minor | STILL-OPEN | PARK | glyph part waits on 312; then shortcut typography only | rerun after 312 |
| 394 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | InputGroupWithIcon 85.3, SpinnerInputGroup 83.1 mira | keep |
| 395 | POST-RELEASE | minor | STILL-OPEN | PARK | defers to #174/#187 | keep |
| 396 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | StepperForm 38-63, NativeSelectForm 57-83 across all styles | task: form stack spacing (cross-style) |
| 397 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | InputOTPForm 0.0 in 7 of 8 styles, maia 95.2 | task: fit-content card width (InputOTPForm); scroller part waits on 311 |
| 398 | POST-RELEASE | minor | STILL-OPEN | QUICK | ItemImage 69.1 mira vs 99.8 elsewhere | task: mira media box size |
| 399 | POST-RELEASE | minor | STILL-OPEN | QUICK | MessageDemo 65.7 mira vs 99.6 vega | task: mira message spacing |
| 400 | POST-RELEASE | minor | STILL-OPEN | DESIGN | waits on 363 (insets) and D192 BETTER rows | keep, blocked by 363 |
| 401 | POST-RELEASE | minor | STILL-OPEN | QUICK | NumberField 80.9/70.2 mira (vega 97.7/91.3); 160 vs 163 px | task: mira number-field width |
| 402 | POST-RELEASE | minor | STILL-OPEN | MEDIUM | Questionnaire 88.9-89.8 mira | keep |
| 403 | POST-RELEASE | minor | STILL-OPEN | QUICK | SidebarDemo 63.4 mira vs 94.6 vega | task: mira sidebar row metrics |
| 404 | POST-RELEASE | minor | DUPLICATE | - | the row says #290 owns it; TableDemo 90.9, DataTable 61.3 | `resolve 404 superseded "dup of 290"` |
| 405 | POST-RELEASE | minor | STILL-OPEN | QUICK | TabsDemo 96.7, inactive labels only | task: mira inactive tab foreground |
| 406 | POST-RELEASE | minor | STILL-OPEN | QUICK | TraceStatic is the 312 glyph; TraceCommit 90.1 last row | narrow to TraceCommit after 312 |
