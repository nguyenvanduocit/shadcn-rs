# T-440: VERDICT-VEGA
> The Vega demos below their target.

- **priority**: medium
- **effort**: M

## Criteria
- [ ] The Vega demos below their target.

```gherkin
Scenario: Issue #1218
  Given each carousel demo drawn alone by docs --verdict
  When its picture is taken
  Then it shows its previous and its next arrow whole

Scenario: Issue #1219
  Given the tags-input page in light and in dark
  When TagsInputWithListbox is drawn
  Then its border is whole and nothing is filled outside it

Scenario: Issue #1224
  Given a table with a table_caption, whose margin_top is 16 px, after its footer
  When TableDemo is drawn
  Then the caption is 16 px under the Total row, as in Chrome, and the demo is back at its floor of 100

Scenario: Issue #1225
  Given MessagePatternDemo beside its React reference
  When it is drawn
  Then the icons under the user's message and the chip at the start of a line stand where Chrome has them
```

## Notes

- lane: normal
- status: parked
- round: 0
- note: Demos under 99: Vega 83 of 389.
- note: Scores are the floors committed on 2026-12-12.

### Open issues

- #1224 (fixed, systemic) · 2026-12-26 · agent · from VERDICT-VEGA · owner VERDICT-VEGA: TableDemo scores 20.4 in Vega light at 16df4cda, 100 on 2026-12-03 (floor 100): the caption touches the Total row, its 16 px gap is gone. By reading, not reproduced in a test: table_caption still sets margin_top(16.0), but `table` in crates/gui/src/layout/engine/typed/table.rs (1a9b45bb, which left the table demos' verdict owed) stacks its children by height and never uses their margins. An engine fix, not padding in table_caption: CSS gives a caption margins on every side, uncollapsed, and Blink (table_layout_algorithm.cc) never makes the table narrower than the caption's min-content width plus its margins. Margins of groups and rows stay ignored. | 2026-12-30 engineer: a table keeps a caption's margins and is never narrower than its min-content width and margins; table_layout/caption.html against Chrome
- #1225 (open, minor) · 2026-12-26 · agent · from VERDICT-VEGA · owner VERDICT-VEGA: MessagePatternDemo scores 95.8 in Vega light at 16df4cda, under its floor of 96.0: the copy and edit icons under the user's message sit about 12 px too far left, and the inline code chip DialogContent at the start of a line lacks its left padding, so that line sits a few pixels left of Chrome's. The cause is not known.
- #1218 (open, minor) · 2026-12-26 · agent · from APP-BASICS · owner VERDICT-VEGA: `docs --verdict` pictures cut the carousel's arrows: CarouselDemo, CarouselPlugin, CarouselSize and CarouselSpacing lack the previous arrow and CarouselOrientation lacks both. The site shows the last four so (CarouselDemo has an animation). Likely cause, not proved: the arrows sit 48 px outside the carousel (`gui::px(-48.0)`, crates/shadcn/src/carousel.rs:236-263), and these demos start at the frame's edge. CarouselApi is centred with room around it and shows both. The floor is 100.0 for all six, so the score does not see it.
- #1219 (fixed, minor) · 2026-12-26 · agent · from APP-BASICS · owner VERDICT-VEGA: TagsInputWithListbox is drawn wrong at 0bf3d002: the corners of its border on the left are missing in light and dark, and in dark a filled box as wide as the page shows behind the 300 px field. Seen with `docs --inspect tags-input -e "screenshot PATH"` and in both `docs --verdict` pictures. The animation on the site, made by older code, shows the whole border. | 2026-12-26 agent: the demo stood in reka's bare ListboxRoot with a styled command(), whose popover fill is as wide as the page and whose clip took a larger corner than the field's in 8697936b. The demo takes both off; gallery_tags_listbox_paints_and_clips_nothing_around_its_field
- #105 (open, minor) · 2026-11-30 · orchestrator · from SLICE · owner VERDICT-VEGA: Run-once shadcn select (crates/shadcn/src/select.rs): the list is a held layer that sleeps while closed, so its popper enter/exit animation no longer plays on open/close (the old list mounted a fresh deferred with popper()). Needs a wake/sleep motion on a dormant node (Div::awake), not built at MVP. Also item-aligned re-placement after the up scroll button first appears relies on the next layout pass reading the positioning closure (Select::placed bump no longer re-renders). | 2026-12-01 owner: re-homed K8->RELEASE: D146: select popper animation is component polish, not K8 | 2026-12-01 owner: re-homed RELEASE->POST-RELEASE: triage: select popper motion polish; needs a Div::awake engine contract; field data ranks it (D115) | 2026-12-26 triage: re-homed POST-RELEASE->VERDICT-VEGA; kept open, needs a run or a closer read to confirm
- #174 (open, minor) · 2026-11-30 · orchestrator · from S9C · owner VERDICT-VEGA: FieldGroupDemo (96): vega cn-field-label group-data-[disabled=true]/field:opacity-50 (style-vega.css:604); crates/shadcn/src/field.rs has no field-level disabled state for the label to read. Needs a field disabled API (PORT-form). | 2026-12-26 triage: re-homed S9->VERDICT-VEGA; read in the code at a96aefa3, still there
- #196 (open, minor) · 2026-11-30 · orchestrator · from S9D · owner VERDICT-VEGA: crates/shadcn/src/item.rs:211-218 item_group gap is always 16; vega :732 also has has-data-[size=sm]:gap-2.5 and has-data-[size=xs]:gap-2 (style-vega.css:732). Sm items sit 6 px further apart per gap. No judged demo shows it (review-batch4 F1). | 2026-12-26 triage: re-homed S9->VERDICT-VEGA; read in the code at a96aefa3, still there
- #203 (open, minor) · 2026-11-30 · orchestrator · from S9C · owner VERDICT-VEGA: TabsTrigger light inactive text is foreground/60 in vega (registry/bases/reka/ui/tabs/TabsTrigger.vue:19-21: text-foreground/60 dark:text-muted-foreground data-active:text-foreground); ours keeps Foreground (crates/shadcn/src/tabs.rs trigger_look text_color). S9C's fix (match (a(), dark()) with Foreground.opacity(0.6)) was reverted: it made light mode read the selection, so 2 more bindings rerun per tab change (score.py --measure slice tab change: 12->14, 16->18; issue from RELOCATE). Engine gap: a binding reruns per bound property (crates/gui/src/layout/binding.rs:87/336/695) and gui has no multi-field or selection-state style binding, so the colour cannot ride on the background binding that already reruns. Needs an engine path (one binding writing background+text_color, or a paint-phase colour) or a perf-lead exception before TabsDemo can take it. Tabs family = slice (done, no PORT owner). | 2026-12-26 triage: re-homed S9->VERDICT-VEGA; read in the code at a96aefa3, still there
- #215 (open, minor) · 2026-11-30 · orchestrator · from S9E · owner VERDICT-VEGA: Chrome raster in verdict: GPU raster (kept, Chair B) anti-aliases rounded corners nondeterministically: code-block ref.png hashes vary run-to-run on ~8 demos (CodeBlockDemo/Destructive/Actions/Ansi/Chat/Tabs/Typeset/Streaming/Diff/Height/Header/Trace/Markdown seen), scores hold except rare 0.1 (CodeBlockHeightDemo 99.5->99.4 once). CPU raster (--disable-gpu or --disable-gpu-rasterization) gives identical hashes but scores 15 rows 0.1-0.3 below the GPU-set baseline every run: AttachmentGroupDemo 99.6->99.5, FormischSelect/TanStackFormSelect/VeeValidateSelectDemo 99.7->99.6, InputGroupWithTooltip 94.0->93.9, InputGroupWithDropdown 93.4->93.3, ItemVariantDemo 8.6->8.5, KbdWithInputGroup 97.2->97.1, MessageDemo 99.3->99.2, MessageActionsDemo 97.3->97.2, MessageScrollerOpeningPositionDemo 68.4->68.3, NumberFieldPercentageDemo 96.9->96.8, PaginationDemo 81.4->81.3, TextareaDisabled 99.6->99.5, ToggleSmallDemo 43.3->43.0. MSAA sample count 0 stays noisy. Deterministic shots need an owner-approved rebase onto CPU raster. | 2026-12-26 triage: re-homed S9->VERDICT-VEGA; kept open, needs a run or a closer read to confirm
- #679 (open, minor) · 2026-12-07 · engineer · from GUI-FX-BLUR · owner VERDICT-VEGA: Filtered Vega verdict for aspect-ratio/avatar/empty/item gives 18 passing React comparisons but reports four Item demos below the committed 100.0 floor (ItemAvatar 99.7, ItemGroup 99.8, ItemLink 99.6, ItemSize 99.8). The same four scores reproduce with colour-only sampling restored. ItemGroup, ItemLink and ItemSize render byte-identical PNGs across the two filter paths; ItemLink and ItemSize do not install a filter. Investigate the Item gallery/reference baseline separately from foreground blur. | 2026-12-26 triage: re-homed RELEASE->VERDICT-VEGA; the committed score floor of 2026-12-12 still shows it, no run since
