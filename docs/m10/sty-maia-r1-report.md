# STY-MAIA round 1 hand-off

Maia is registered as a runtime `Design` preset. The corrected D185 light verdict scores **96/100** across **389** demos. **295 reach 99**, with 4 docs fixture differences and 90 component investigations below target. The first React survey scored 70/100.

Under the preceding Vue reference, Maia moved from 85 to 98, with 317 of 389 demos reaching 99. Thirteen demos were below their individual floors at that checkpoint.

## Round 2 review fixes

| Review finding | Reproduced before the fix | Verified after the fix |
| --- | --- | --- |
| Item design switch | One outline XS Item with image, title and description executed 9 bindings. A list of 32 executed 288. | Both list sizes execute 9 bindings, with 0 component setups and 0 unmounts. The content moves to the Maia inset. A sibling theme override changes its own description line height and preserves the caller's width. |
| XS Item in a dropdown | The content started 13 px from the left and 11 px from the top of its Item, including the 1 px border. | The dropdown entry's typed `.item(...)` slot puts content 1 px from each edge. A caller's 8 px padding gives 9 px on both axes. A constructed Item passed to `.child(...)` retains its standalone insets. |
| Unsized Kbd icon | A Check glyph measured 16 × 16 px. | It measures 12 × 12 px. A sibling given an explicit 18 px size measures 18 × 18 px. |
| Small Item inset | Setting a scalar against the old public API failed to compile because it required two dimensions. | A custom 7 px vertical inset produces 9 px horizontally. The upper and left edges measured 8 and 10 px including the border. |

All five regression scenarios passed plain and with `GUI_COLD_CHECK=1`. The switch probe runs through `tools/measures.txt`. Item geometry and typography presets are shared within each design and theme scope. All eight pinned React sheets use the same XS dropdown rule, 12 px default for unsized Kbd SVGs, and a 2 px difference between the horizontal and vertical small Item insets. The gallery now uses the typed menu slot with its explicit 8 px inset. [Regression scenarios](../../crates/shadcn/tests/maia_item.rs) · [Maia stylesheet](../../crates/shadcn/verdict/react/.shadcn-ui/apps/v4/registry/styles/style-maia.css#L724)

The light verdict on port 5402 held all 15 Item and Kbd floors in each style. ItemDropdown and ItemSize scored 100 in both. The two demos below 99 were KbdGroup at 97.9 in each style and KbdWithInputGroup at 97.3 in Maia and 97.2 in Vega. The docs harness measured 388 bindings on navigation, 406 on sort, 1,197 on filter and zero on the steady frame. The shadcn all-targets check exited 0.

Public API changes in this round are `MenuEntry<DropdownMenu, V>::item`, the scalar `Parts::item_small_padding` field and setter, and its scalar `DesignHandle::item_small_padding()` accessor. The six generated signature lines, including re-exports, are recorded in the [shadcn API snapshot](../api/shadcn.txt).

## Component and docs changes

- Bubble reactions now extend past the top or bottom edge by three quarters of their measured height, as in all eight React sheets. Empty and Item expose `description_with` so a fixture can style the description's text node. EmptyBackground uses that hook for its 320 px text column and ItemDropdown for its single-spaced email.

- Added `ItemSize::Xs` to Item and ItemLink. `ItemSizeParts` carries its per-style insets, gaps and description size. The image slot is 24 px across all eight React sheets. The horizontal inset is 2 px wider than the vertical inset. Image corners use the next smaller radius step, with the smallest step retained. Descriptions keep the style's leading and use its XS description type step. The four values that vary are recorded below and in the style checklist. [Style checklist](styles-fields.md)

- Updated the Vega, Nova, Maia and Lyra constants for Bubble, Code Block, Item, Kbd, Message, MessageScroller, Toggle Group and Trace. Empty and Table use shared text and density roles. The React Spinner sets its own size to 16 px across all eight styles. The native spinner now does likewise and accepts a caller override.
- MessageScroller reads its default gap from the active design for both scroll calculations and row padding. The explicit viewport gap still takes precedence. The compact presets use 24 px. Vega and Maia use 32 px.
- In `crates/shadcn/examples/docs/pages/message_scroller.rs`, the bordered header’s bottom padding and the bordered footer’s top padding now read `density.card.padding`. The orchestrator enabled Maia in the docs style picker.
- Kept the two docs table track lists. GUI sizes intrinsic tracks within each row’s grid. Its shared virtual column model records the largest observed pixel width and lacks proportional surplus distribution and colspan sizing. The POST-RELEASE issue records the layout requirement. [Issue ledger](../issues.tsv)
- SpinnerButton’s inline-start icon, BubblePopover’s icon-xs button and MessageScroller’s React content padding belong to the docs migration.

## React component findings

- The pinned Radix ToggleGroup defaults to spacing 2, an 8 px gap. The native default now follows it. The Single, Default, Large and Small Vue fixtures and the joined text showcase explicitly request spacing 0. The MessageScroller anchoring example at line 146 inherits the group default in both implementations. [Pinned ToggleGroup source, line 26](../../crates/shadcn/verdict/react/.shadcn-ui/apps/v4/registry/bases/radix/ui/toggle-group.tsx#L26)
- React's TraceStatus and SubagentRunning examples pass an animated Lucide LoaderCircle without an explicit size. The Trace slot sizes that glyph to 14 px in Lyra and Mira and 16 px elsewhere. DOCS-REACT replaced the fixed-size Spinner in both native fixtures with the same animated icon. [TraceStatus](../../crates/shadcn/verdict/react/.shadcn-ui/apps/v4/examples/radix/trace-status.tsx#L32) · [SubagentRunning](../../crates/shadcn/verdict/react/.shadcn-ui/apps/v4/examples/radix/subagent-running.tsx#L20)
- D189 accepts one binding per table for the body role. Design supplies that role and the nearest Theme supplies the type scale, tracking and fonts. Independent theme overrides can therefore style sibling tables differently. Navigation's accepted budget is 388 bindings. Sort and filter retain their budgets of 406 and 1,197. Cell and header geometry use shared Design presets. [D189](../decisions.tsv)

- Unwrapped CodeBlock content now grows to the longest line and preserves vertical overflow in a height-limited block. All 25 CodeBlock demos met their individual floors on both Maia and Vega. Maia’s Wrap demo rose from 98.5 to 99.2. Seven Maia per-demo floors rose. These focused results bring the recorded baselines to 189 demos at or above 99, with 146 fixture differences and 54 component candidates below 99.
- Removing the space after a CodeBlock title icon improved ANSI but lowered RTL from 91.5 to 90.4 on both styles. The Arabic label is narrower in the native capture. The final change retains the existing title spacing and the RTL floor.
- The six improved CodeBlock fixtures still below 99 are Header 92.9, FloatingActions 93.2, Languages 94.3, StartLine 77.2, Tabs 81.8 and Typeset 71.2. Both CodeBlock scenario tests passed plain and with `GUI_COLD_CHECK=1`.
- The TableDemo row heights match. Its column widths still depend on the shared table layout work recorded in the issue ledger. TraceStatic differs at the git-branch glyph, which has different paths in the native and reference Lucide releases. [Issue ledger](../issues.tsv)
- CodeBlockTrace wraps the port number onto a different line at the same block width. TestResults also differs at a line break. The existing code-wrapping issue includes a reproducer with native text metrics and browser character bounds. [Issue ledger](../issues.tsv)
- KbdGroup’s inline group sits one logical pixel higher in the native gallery’s centered row than in the React paragraph. The shared input-group addon now gives Maia keys six pixels of horizontal padding and a 10% muted-foreground background. KbdWithInputGroup rose from 95.8 to 97.3. Moving only the native placeholder down one logical pixel reduced its grayscale error from 85,296 to 19,194. Both key glyphs and the search icon aligned best at their original positions. The remaining placeholder discrepancy matches S9D. [Input baseline issue](../issues.tsv)
- Of the 54 component candidates still below 99 after the CodeBlock change, 24 use Vue forms whose FieldLabel specifies snug leading. They match all 24 cases isolated by the Field owner. The native label follows the React role. These 24 belong with the docs migration, leaving 30 other candidates in that checkpoint. [FieldLabel comparison](sty-nova-r1-report.md#fieldlabel-under-d185)
- In Nova, an unsized icon in the native ToggleGroupSmall fixture picked up the new 14 px toggle default. The mapped Vue demo explicitly gives each icon a 16 px width and height. The icons helper in `examples/docs/pages/toggle_group.rs` now sets that size on the three glyphs. [Nova measurements](sty-nova-r1-report.md#d185-verdict)
- Rerunning the release docs harness reproduced 571 bindings on sort and 1,692 on filter, against 406 and 1,197 before the table change. The increases equal one padding binding per new cell across 33 and 99 five-cell rows. The expanded Maia scenario passed plain and cold. It verifies that switching the mounted header and cell changes their content insets from 8 to 12 pixels and preserves node identity. Table now creates two shared presets per design handle. The cell reads padding, and the header reads height and horizontal padding. [Preset brief](gui-preset-brief.md)

## Verification

- The orchestrator stopped the final Maia `score.py --measure` run to free the shared Cargo queue. It ended by SIGTERM (status −15) before it issued a case count. Lyra owns the shared full measurement. The table counts below were measured locally on the post-port harness.
- The matched-reference BubbleVariants control and updated captures agreed in all four styles. Vega and Nova each scored 1.8 with 13.17% differing ink before and after the reaction change, at 384 × 746 px native and 384 × 764 px in Chrome. Maia held at 2.5 (12.49% differing) and Lyra at 74.5 (10.52%). The ghost Markdown leading is tracked by STY-API issue 327.

- The post-port docs measurement harness exited 0 with 388 navigation bindings, 406 sort bindings and 1,197 filter bindings. Sort and filter mounted zero components. The steady frame ran zero setups, unmounts and bindings. [D189](../decisions.tsv)
- The mounted XS Item scenario passed plain and cold. It checked the 24 px image, horizontal inset, row gap and title-to-description gap through a live Vega-to-Maia switch.
- The styled Empty description scenario passed plain and cold. Across a live Vega-to-Lyra switch, the description kept its node ID and 100 px width cap, and its height decreased with Lyra’s smaller text role. Its undecorated sibling remained wider than 100 px.
- All ten Vega Item demo scores met their per-demo floors on the XS build before the docs fixtures started using XS. The three Table scenarios in `flow_data.rs` passed plain and cold against the post-port release libraries. They cover sorting and filtering a windowed table, row selection semantics and the last row's border.
- After the docs migration, ItemSizeDemo rose to 100 in Vega. SubagentRunning and TraceStatus both scored 100 in Vega, Lyra and Maia. All 67 per-demo floors held across the checked pages (29 Vega, 19 Lyra, 19 Maia).
- With the reaction positioning change, Reactions, Popover and Tooltip scored 99.2, 100 and 100 in Maia. The three scored 99.1, 100 and 100 in both Vega and Nova and 99.4, 100 and 99.6 in Lyra. All 60 Bubble and Empty scores held or rose against identical browser captures. The Bubble and Empty gallery scripts passed in plain and cold modes.
- The archived Lyra gallery reproduced the five previous Bubble, CodeBlock and MessageScroller scores against the same browser captures. The changed pixels on BubbleReactions and BubbleTooltip were confined to the resized docs buttons. OpeningPosition changed inside its transcript after the docs viewport gained card padding. Its footer was identical. In CodeBlock, the preceding Destructive fixture grew from 164 to 186 logical pixels, shifting Height and Highlighting down the page. An isolated 2× capture reproduced 99.4 and 99.2 at an integer origin and 100 for both at a quarter-pixel offset. The block and flex layouts produced identical images at all four offsets tested.

- InputGroupWithDropdown scored 93.6 with the former explicit group/button corners (12.8/11 px) and 93.4 with the scoped 16 px theme radius. Both runs used the same reference and had exactly 891 mismatching pixels. Union ink fell from 13,871 to 13,475 pixels. The scoped probe's native image was byte-identical to the full gallery specimen. The baseline records 93.4, comparator denominator; see the STY-NOVA POST-RELEASE scorer issue. [Scorer issue](../issues.tsv)
- Replaying all 17 ToggleGroup and MessageScroller demos against identical references for each style yielded 68 comparisons. ToggleGroupDemo and ToggleGroupDisabled rose from 0 to 100 in all four styles. MessageScrollerAnchoring rose from 96.2 to 99.4 on Vega, 96.2 to 99.7 on Nova, 97.9 to 99.4 on Maia and 97.4 to 99.9 on Lyra. Every other row held its control score, including Lyra OpeningPosition at 67.8.

- The component test binary built at 07:48 on December 3 passed the Spinner default and explicit-size scenario and the mounted Vega-to-Maia Table geometry scenario in both normal and cold modes. Four invocations exited 0. These checks cover the component instances. The full docs scenario and the measurement run have separate results.

- The ported release binary passed the Table, Spinner and Toggle Group gallery scripts plain and cold. All three Sonner demos met their individual floors on both Maia and Vega. In a 1440 × 900 release docs session at scale 1, clicking Theming took 34 setups and 388 bindings. The route mounts three table headers and one table-wide text role. Sharing both header dimensions removed six bindings from the earlier 394. The live body text role contributes the remaining one above the original 387.
- The shared follow-up judged 123 Maia, 118 Vega, 39 Nova and 14 Lyra demos. ToggleGroupSmall scored 100 in all four. All 25 CodeBlock demos met their individual floors in Maia, Vega and Nova. Nova’s Height scored 99.4, both ShowMore demos scored 45.4, and RTL scored 91.4. The two marker demos requested for Lyra and Nova scored 99.4 (MarkerDemo) and 100 (MarkerStatusDemo) in each style. BadgeSecondary, BadgeDestructive, BadgeOutline and ProgressDemo each held 100 in Maia.
- In the first follow-up capture, SpinnerBadge fell from 58.3 to 0 on Maia and from 58.2 to 0 on Vega. The native row widened by 12 px because all three spinners used 16 px inside badges that explicitly force 12 px on the reference. In Lyra, ToggleGroupDemo scored 0 against its saved 99 floor. Its earlier full React capture already showed the same 100 px native and 130 px reference widths. The React group defaults to 8 px spacing. Maia InputGroupWithDropdown scored 93.4 against 93.6 in both the control and the new capture.
- The ten improved Maia scores raised the count at or above 99 to 195. Of the 194 remaining, 141 are classified as docs fixtures, including KbdGroup. Another 24 match the Vue FieldLabel difference. The remaining 29 include the S9D input alignment and the shared table layout issue.
- The focused React run judged all 21 Kbd, Spinner and Toggle Group demos. All met their individual floors. KbdWithInputGroup was the only score to change, and its floor is now 97.3. The runner exited 1 because seven demos still scored below its absolute pass threshold. The per-demo comparison exited 0.
- The three Maia scenarios passed plain and cold on the final build. The Vega-to-Maia switch retained node identity and performed zero renders. The earlier content and data suites passed all 26 cases in both modes.
- Across the initial ten component families, 90 native Vega captures matched their earlier captures byte for byte. After the Item leading and docs card changes, the 21 Item and MessageScroller captures and both Table captures also matched. The latter two scored 0.0 for DataTableDemo and 100 for TableDemo, both at their floors.
- Fresh Vega Trace, Plan, Tool and Stack Trace verdicts scored 96/100 across 28 demos and met all per-demo floors. TaskDemo scored 42.5, equal to its floor. Reusing earlier browser captures produced 100/100 over the same pages.
- All seven MessageScroller scenarios passed plain and with `GUI_COLD_CHECK=1`, including the Vega-to-Nova switch and the explicit gap override. The cold run used the executable from the successful plain build while concurrent GUI edits blocked a rebuild. All 11 native Vega MessageScroller captures from the final gap build were byte-identical to the earlier captures.
- The post-edit `python3 tools/score.py --measure` exited 1 after 69 cases, with one failed harness and six binding-count increases. Select option mounts rose from 4,002 to 10,002 at 1,000 rows and from 40,002 to 100,002 at 10,000 rows. Accordion rose from 3 to 4. Docs navigation rose from 387 to 394, sorting from 406 to 571 and filtering from 1,197 to 1,692. Rerunning `data_measure` reproduced the accordion assertion at line 126. Its table interaction test passed. The initial full measurement had zero regressions.

## Fields against React 45bbf9ba

Padding pairs use horizontal/vertical order. Radius values name upstream radius steps. `Step` leading reads the font size step’s own line height. The compact MessageScroller field carries the approved `Ladder: space s8.` tag, where upstream gap-8 is 32 px. The four remaining columns document the values needed when those presets are ported.

| field | vega | nova | maia | lyra | mira | luma | rhea | sera |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| bubble_padding (x/y px) | 12/8 | 12/8 | 14/10 | 10/8 | 10/6 | 14/10 | 12/10 | 16/12 |
| item_xs.inset_y (x = y + 2 px) | 8 | 8 | 10 | 8 | 8 | 10 | 8 | 10 |
| item_xs.gap (px) | 8 | 8 | 10 | 8 | 10 | 10 | 8 | 10 |
| item_xs.content_gap (px) | 0 | 0 | 2 | 0 | 2 | 2 | 2 | 2 |
| item_xs.description_size | xs | xs | sm | xs | xs | sm | sm | sm |
| message_scroller.gap (px) | 32 | 24 | 32 | 24 | 24 | 32 | 32 | 32 |
| message_gap (px) | 8 | 8 | 8 | 6 | 6 | 8 | 8 | 8 |
| message_content_gap (px) | 10 | 10 | 10 | 8 | 8 | 10 | 10 | 10 |
| joined_toggle_padding (px) | 8 | 8 | 12 | 8 | 8 | 12 | 8 | 24 |
| joined_toggle_corner | md | lg | 3xl | none | md | 3xl | 2xl | none |
| item_small_padding (vertical px, horizontal adds 2) | 10 | 10 | 12 | 10 | 10 | 12 | 12 | 12 |
| item_small_gap (px) | 10 | 10 | 14 | 10 | 10 | 14 | 14 | 14 |
| item_image_corner (default and small) | sm | sm | lg | none | sm | xl | xl | none |
| item_title (size/leading/weight/case) | sm/snug/500/as-written | sm/snug/500/as-written | sm/snug/500/as-written | xs/step/500/as-written | xs/snug/500/as-written | sm/snug/500/as-written | sm/snug/500/as-written | xs/snug/600/uppercase |
| item_description_leading | Normal | Normal | Step | Relaxed | Relaxed | Step | Step | Relaxed |
| code_block.corner_small | lg | lg | lg | none | md | xl | xl | none |
| kbd.tooltip_corner | sm | sm | 4xl | none | sm | lg | lg | none |
| trace.gap (px) | 8 | 8 | 12 | 8 | 6 | 12 | 8 | 12 |
| trace.body_top (px) | 8 | 8 | 10 | 8 | 6 | 10 | 8 | 12 |
| trace.body_padding (px) | 16 | 16 | 16 | 15 | 15 | 16 | 16 | 16 |
| trace.icon (px) | 16 | 16 | 16 | 14 | 14 | 16 | 16 | 16 |
| trace.corner | md | md | lg | none | sm | lg | lg | none |

## Corrected React verdict

The full light run captured all 389 references and scored 95.60 before rounding. The updated docs binary replayed those same references and scored **95.86**, or **96/100**. EmptyBackground rose from 0 to 100 and DataTable rose from 71.8 to 74.8 between the two renders. The other 387 scores held. All four styles scored 100 on the migrated EmptyBackground fixture. The Item, Empty and Bubble gallery scenarios passed plain and cold.

The full replay graded 366 demos PASS, 7 WARN, 14 FAIL and 2 BETTER. The subsequent DOCS-REACT rerun restored ButtonGroupInputGroup to 92.8 and raised KbdWithButton to 100. **295 demos now reach 99.** The remaining 94 include 4 docs fixture differences and 90 component investigations, including two existing BETTER decisions. [Every below-target demo, with score, reference, ink dimensions and evidence](sty-maia-react-below-99.tsv)

Three D185 fixture rebaselines and one accepted subpixel change remain after the focused rerun. Each had white cropped corners and white page samples.

| Demo | Previous floor → replay | Evidence |
| --- | --- | --- |
| ButtonGroupWithSelectDemo | 95.0 → 76.0 | Fixture now follows React (D185). The intrinsic trigger shifts the chevron and arrow 5 physical pixels and the placeholder 4. The row is 294 × 36 px native and 291 × 36 px in React. Gap filed as issue 333, STY-API. |
| CodeBlockAnsiDemo | 97.7 → 97.6 | Accepted subpixel change. Native ink height changed from 266 to 267 px and the reference held at 267 px. The root cause of this specific tenth of a point has not been isolated. See issue 321. |
| MessageScrollerPreviousContextDemo | 65.1 → 64.3 | Fixture now follows React (D185). Updated viewport padding and caption. Previous-item peek gap filed as issue 325. |
| MessageScrollerOpeningPositionDemo | 64.7 → 62.7 | Fixture now follows React (D185). The viewport gained card padding. The earlier same-reference control ruled out ToggleGroup spacing. Opening scroll gap filed as issue 325. |

The new aggregate floor is 96. The full per-demo comparison exited 0 with all 389 rows present. [Maia baseline](../../crates/shadcn/verdict/baseline/maia.tsv)

## Earlier Vue demos below 99

| page | demo | score |
| --- | --- | --- |
| field | FieldResponsiveDemo.vue | 33.4 |
| accordion | AccordionDemo.vue | 41.8 |
| sidebar | SidebarDemo.vue | 48.5 |
| input-group | InputGroupWithButtonGroup.vue | 56.5 |
| message-scroller | MessageScrollerPreviousContextDemo.vue | 59.3 |
| chart | ChartDemo.vue | 64.8 |
| message-scroller | MessageScrollerOpeningPositionDemo.vue | 70.0 |
| table | DataTableDemo.vue | 73.5 |
| message-scroller | MessageScrollerVisibilityDemo.vue | 76.4 |
| command | CommandDemo.vue | 79.5 |
| calendar | CalendarDemo.vue | 85.7 |
| calendar | CalendarYearAndMonthSelector.vue | 86.9 |
| message-scroller | MessageScrollerScrollableDemo.vue | 87.3 |
| table | TableDemo.vue | 88.5 |
| combobox | ComboboxTimezoneDemo.vue | 90.2 |
| message-scroller | MessageScrollerLoadHistoryDemo.vue | 90.4 |
| number-field | NumberFieldCurrencyDemo.vue | 91.4 |
| message-scroller | MessageScrollerCommandsDemo.vue | 92.4 |
| button-group | ButtonGroupInputGroupDemo.vue | 92.8 |
| input-group | InputGroupWithDropdown.vue | 93.6 |
| input-group | InputGroupWithTooltip.vue | 93.8 |
| chat | CheckpointDemo.vue | 94.4 |
| button-group | ButtonGroupWithInputDemo.vue | 94.9 |
| message-scroller | MessageScrollerGroupChatDemo.vue | 94.9 |
| input-group | InputGroupWithIcon.vue | 95.2 |
| code-block | CodeBlockTraceDemo.vue | 95.3 |
| message | MessagePatternDemo.vue | 95.3 |
| terminal | TerminalDemo.vue | 95.3 |
| code-block | CodeBlockRTLDemo.vue | 95.6 |
| kbd | KbdWithInputGroup.vue | 95.8 |
| number-field | NumberFieldDecimalDemo.vue | 95.8 |
| button-group | ButtonGroupWithSelectDemo.vue | 95.9 |
| questionnaire | QuestionnaireCardDemo.vue | 96.0 |
| code-block | CodeBlockActionsDemo.vue | 96.2 |
| field | FieldGroupDemo.vue | 96.3 |
| input | InputWithLabel.vue | 96.4 |
| input-group | InputGroupWithButton.vue | 96.7 |
| calendar | CalendarNaturalLanguagePicker.vue | 96.8 |
| native-select | NativeSelectInvalidDemo.vue | 96.9 |
| number-field | NumberFieldPercentageDemo.vue | 96.9 |
| tabs | TabsDemo.vue | 96.9 |
| plan | TaskDemo.vue | 96.9 |
| form_formisch | FormischCheckbox.vue | 97.2 |
| form_tanstack | TanStackFormCheckbox.vue | 97.2 |
| form_vee | VeeValidateCheckboxDemo.vue | 97.2 |
| code-block | CodeBlockTabsDemo.vue | 97.3 |
| input-group | InputGroupWithText.vue | 97.4 |
| test-results | TestResultsDemo.vue | 97.4 |
| input | InputDemo.vue | 97.5 |
| message | MessageActionsDemo.vue | 97.5 |
| form_formisch | FormischDemo.vue | 97.6 |
| form_tanstack | TanStackFormDemo.vue | 97.6 |
| form_vee | VeeValidateDemo.vue | 97.6 |
| number-field | NumberFieldDemo.vue | 97.7 |
| input-group | InputGroupDemo.vue | 97.8 |
| input | InputWithText.vue | 97.8 |
| kbd | KbdGroupDemo.vue | 97.9 |
| code-block | CodeBlockLanguagesDemo.vue | 98.1 |
| form_formisch | FormischArray.vue | 98.1 |
| form | NumberFieldFormDemo.vue | 98.1 |
| form_vee | VeeValidateArrayDemo.vue | 98.1 |
| calendar | CalendarSystems.vue | 98.3 |
| code-block | CodeBlockFloatingActionsDemo.vue | 98.3 |
| code-block | CodeBlockHeaderDemo.vue | 98.3 |
| spinner | SpinnerInputGroupDemo.vue | 98.3 |
| form | InputFormAutoAnimate.vue | 98.4 |
| number-field | NumberFieldDisabledDemo.vue | 98.4 |
| code-block | CodeBlockWrapDemo.vue | 98.5 |
| code-block | CodeBlockBasicDemo.vue | 98.7 |
| input | InputWithButton.vue | 98.7 |
| input-group | InputGroupWithLabel.vue | 98.8 |
| form_tanstack | TanStackFormArray.vue | 98.9 |
