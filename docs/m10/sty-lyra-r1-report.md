# STY-LYRA round one

## Round two review

The square-specimen regression covers a crop at the page origin on light and dark backgrounds. The old sampler returned gray from inside the specimen and accepted a two-tone backdrop. The scorer now looks immediately outside the crop, starting at its four corners and using edge midpoints where the page boundary clips a corner. Three distinct exterior pixels must agree within the 8-level ink threshold. Otherwise the demo reports an error. A whole-page crop reports that no exterior background is available. On 168 available Vega and 31 Lyra references, all four exterior samples agreed with the previous page background. A later scroller capture exposed a gray decoration beside one corner. The three-corner rule handles that case. The tests cover an outlier at each corner, a 2–2 split, the page origin, a full-width strip and a whole-page crop.

All eight pinned sheets specify destructive/40 for the destructive button’s keyboard-focus border and muted for the pressed toggle fill. With the former code, Tab focus painted an opaque gray border and a pressed outline toggle picked up a deliberately red accent. The corrected tests inspect the mounted colors in both schemes across Vega, Nova, Maia and Lyra. Both pass plain and cold.

The compact-tier gap moved from `Parts::pagination_gap` to `PaginationParts::gap`, exposed by `DesignHandle::pagination()`. Its registration is `Ladder: space s1` (4/2/4/2/2/4/4/4 px). `SidebarParts::content_gap` now carries `Ladder: space s2` (8/0/8/0/0/8/8/8 px). The schema check looked up each struct declaration and required the corresponding tag inside its body. Both checks failed on the previous declarations and passed after registration. The docs and stress examples built after the field, presets and callers were updated.

The final targeted verdict covered badge, button, pagination, progress, sidebar, toggle and toggle-group. Vega and Lyra each scored 100/100 over 31 demos, with no unjudged demos. The debug and release verdict JSONs matched per style. Native verdict and `compare.mjs` exited 0 for both. Only SidebarDemo was below 99 (Vega 94.6, Lyra 93.7). Both met their per-demo floors.

The first queued full measurement exited 0 at 09:06 with 38 cases and zero regressions. Four harness commands failed. It recorded three bindings for `data/accordion`. The missing cases covered layout, slice, base and one relocate interaction.

Maia’s shared bubble fix raised three Lyra per-demo floors after the full survey. On the same references BubbleReactions went from 73.9 to 99.4, BubblePopover from 74.4 to 100, and BubbleTooltip from 74.2 to 99.6.

The final shared `python3 tools/score.py --measure` invocation exited 0 at 09:23. It recorded 65 cases, zero regressions, three accordion bindings and one failed command. Comparing case IDs identified `slice_measure` as the missing harness. Running that exact release command alone exited 0 with all three tests passing and all eight missing scoreboard cases present. Coverage across the two commands was 73/73, including the new motion/mixed-grid case. The raw slice harness printed ten interactions. Setups, unmounts and bindings held against the prior measurement except for the two D190-approved option mounts. They used 4,005 and 40,005 bindings at 1,000 and 10,000 rows respectively.

All seven comparator tests passed plain and cold with the three-corner rule. On the actual Lyra bubble and message-scroller references the former sampler rejected ten captures. The new sampler judged all 20. MessageScrollerPreviousContext scored 84.4 against its 84.4 floor. MessageScrollerOpeningPosition scored 67.8 against the previous 74.8 floor, with a 385 × 606 px reference and 385 × 607 px native result. The same 67.8 was measured with the previous white page sample. The three raised bubble rows all reproduced. The per-row comparison initially exited 1 for OpeningPosition alone. The orchestrator accepted 67.8 as the corrected floor under STY-API #325. Both scrollers carry existing BETTER entries for their initial scroll positions. In OpeningPosition the native example keeps the requested 64 px of previous context, while the React example settles at its scroll limit. The final Lyra bubble and message-scroller floor check exited 0.

## Official React baseline

**Lyra scored 88/100 across 389 light demos.** The mean was 87.79 against 323 React examples and 66 Vue fallbacks. 254 demos reached 99. Of the 135 below target, 74 match documented fixture differences and 61 are component candidates. Verdict graded 59 demos FAIL.

The previous React baseline scored 73. The comparator correction alone scored 70.58. A later docs and spinner replay scored 78.76, and the current run includes the badge sizing and React fixture updates. The Lyra floor is 88.

The tables below list every below-target demo. The classification joins the exact page and demo name to `crates/shadcn/verdict/react/demo-diff.tsv`. The machine-readable list is `target/shadcn-verdict/lyra/all/below-99.tsv`.

The original comparator gave BadgeSecondary, BadgeOutline and ProgressDemo zero. Their React crop corners were RGB (245,245,245), (229,229,229) and (23,23,23) on a white page. Sampling the crop corner counted the white native gallery frame as ink. The full-survey scorer took its sample from the uncropped page. Round two restricts sampling to the area immediately outside the specimen. In a regression test, the previous sampler returned gray for a badge on white. The test also covers a dark page.

Seven Lyra rows fell on the later replay of the same references and corrected comparator. Their previous floors are still in force. BubbleReactionsDemo 73.9 → 73.8, BubbleTooltipDemo 74.2 → 73.6, CodeBlockHeightDemo 100.0 → 99.4, CodeBlockHighlightingDemo 100.0 → 99.2, MessageScrollerOpeningPositionDemo 74.8 → 67.8, SubagentRunningDemo 100.0 → 99.1, TraceStatusDemo 100.0 → 99.4.

## Vega comparator survey

**Vega scored 88/100 across 389 light demos.** The mean was 88.02. 265 demos reached 99. The 124 below target include 68 documented fixture differences and 56 component candidates. All 389 references were captured on port 5403. Verdict graded 52 demos FAIL. Each below-target row is classified in `target/shadcn-verdict/vega/all/below-99.tsv`.

Four rows scored below the original survey. The retained floors appear in the last column.

| Demo | Old → new | Evidence | Floor |
| --- | --- | --- | --- |
| BubbleTooltipDemo | 76.8 → 76.7 | The crop and page samples were both white. The previous floor is retained. | 76.8 |
| CodeBlockAnsiDemo | 97.7 → 97.6 | The crop and page samples were both white. The previous floor is retained. | 97.7 |
| MessageScrollerPreviousContextDemo | 69.5 → 63.8 | The crop and page samples were both white. The previous floor is retained. | 69.5 |
| NativeSelectInvalidDemo | 98.9 → 65.5 | comparator background fix (old corner sample was a border colour) | 65.5 |

NativeSelectInvalid provides a controlled comparison. Its cropped corner was RGB (252, 227, 228), and the uncropped page was white. Changing just the background sample back to the crop colour on the same screenshot gave 99.4 with ink widths of 768 px on both sides. The genuine page sample scored 65.5 and exposed a 117 px reference beside a 113 px native control. Every screenshot byte outside that one pixel was verified identical after decoding.

Of 121 rows above the original Vega scores, none used an explicit specimen selector. BadgeSecondary, BadgeDestructive, BadgeOutline and ProgressDemo stayed at 100. SidebarDemo rose from 4.6 to 94.5 and had a coloured crop corner. The full run also includes component and fixture updates. DOCS-REACT raised CalendarNaturalLanguagePicker to 97.3 while the survey was in flight. Its newer floor is preserved.

A later targeted Vega replay on the same references measured BubbleTooltipDemo 76.7, CalendarNaturalLanguagePicker 97.3, CodeBlockAnsiDemo 97.6, MessageScrollerPreviousContextDemo 63.8, NativeSelectInvalidDemo 65.5. The badge and attachment scenarios passed both plain and with `GUI_COLD_CHECK=1`.

## Component and docs changes

- Marker uses body typography and the thread glyph size shared by trace and marker in all eight sheets (16/16/16/14/14/16/16/16 px). The muted progress track uses the existing indicator corner role. Maia uses its 4xl theme-radius step for this role, shared with the slider track. These changes add no design fields.
- The three standalone Lyra badges and ProgressDemo reached 100 after the scorer correction. Both progress bars measured 461 × 4 px. Combined BadgeDemo went from 0 to 100 after the docs migration aligned the native fixture with React.
- The spinner default is explicitly 16 px. The marker slot preserves that explicit size and anchors it at the leading top edge. MarkerStatusDemo improved from 95.9 to 100 and MarkerDemo from 98.1 to 99.4. MarkerLinkButton measures 98.9. Every differing pixel is in the GitBranch icon covered by the Lucide version issue.
- The public `badge()` builder now returns `Badge`. It provides `child`, `children`, `icon_start`, `icon_end` and `into_div`, and implements `Styled`, `Fluent` and `IntoElement`. The existing glob export in `lib.rs` exports it. The fidelity and stress helpers finish their builders with `into_div()`. The three SpinnerBadge specimens use the leading icon slot.
- Badge glyphs derive from `spacing.glyph.xs` in all eight sheets (12/12/12/12/10/12/12/12 px). A boxed badge uses its normal horizontal padding less 2 px on a marked side, giving 6/6/6/6/6/6/6/0 px including Sera’s unpadded text badge. An explicitly sized direct icon inherits this glyph role. A nested explicit size remains with its owner. Vertical attachment media gives an immediate spinner a 24 px box in all eight sheets.
- Default button leading insets in sheet order are 8/8/10/8/6/10/10/16 px. `Button::icon_start` already uses `spacing.beside_icon`. DOCS-REACT marked both spinners in ButtonLoading as inline-start, including the spinner appended after Downloading.
- Presets touched were `VEGA`, `NOVA`, `MAIA`, and `LYRA`. Each selects its component geometry and typography from the design in scope. Switching a mounted Vega toggle to Lyra changes its height from 36 to 32 px with zero renders.
- Command rows use horizontal/vertical padding of 8/6, 8/6, 12/8 and 8/8 px respectively. Command uses the styled React cmdk heading. Combobox selects its own label through the shared list implementation. Vue-only heading exceptions have been removed by VERDICT-REACT.
- Targeted checks against the matching Vue fixtures measured SidebarDemo at 100 in all four styles, Lyra AccordionDemo at 100, Lyra AlertDemo at 99.4, Nova FieldRadio at 99.7 and TagsInputWithListbox at 100 in Vega, Nova and Lyra. Maia InputGroupWithButtonGroup reached 100 against React with both bounds at 338 × 36 px.
- The docs changes are the Lyra picker row in `examples/docs/main.rs` (orchestrator), paragraph spacing in `pages/alert.rs`, bare listbox padding in `pages/tags_input.rs`, and inline label selection in `pages/checkbox.rs`, `pages/switch.rs` and `pages/radio_group.rs`. The accordion docs already used the reference’s fixed paragraph gap.
- React’s default buttons in all four presets use primary at 80% alpha on hover. Secondary buttons mix 5% foreground into secondary in OKLCH. Link buttons underline on hover. ButtonLoading maps to a different React fixture with two actions. Nova’s small toggle uses a 14 px glyph while Lyra’s uses 16 px. The ordinary small-button glyph is 14 px in both. An approved `ToggleParts::small_glyph` supplies the distinct toggle size through the existing typography binding. The mounted glyph retained its node identity across a Lyra→Nova switch in plain and cold scenarios. Nova ToggleSmallDemo rose from 51.9 to 100.0, with matching 10 × 11 px ink bounds. The 13 Vega accordion, toggle and toggle-group demos matched every baseline row exactly.

## Verification

The workspace `tools/check.sh` run exited 1. Its build and Clippy steps encountered concurrent changes in gui, chatcn and gallery examples. A separate all-target shadcn Clippy run reported four errors in the docs chart page and one in the avatar test. The docs and stress build passed again after the shared calendar change.

The measurement immediately after the accordion correction exited 0 with 72 cases, zero regressions and zero failed commands. It recorded three bindings for `data/accordion`. The intermediate retry during concurrent GUI development produced only 43 cases.

The Vega→Lyra zero-render scenario, the four-preset command row scenario, accordion scenarios, sidebar and radio flows, and the standalone/inline label scenario passed plain and cold. The targeted Vega comparison covered 28 demos and recorded zero numerical regressions against the React baseline. A fresh Vega run after the hover and attachment changes matched all 18 button and attachment baseline scores exactly. It scored 87/100 and exited 1 with the existing failures on ButtonDefault (69.0), ButtonLoading (0.0) and ButtonSize (0.0). The attachment trigger scenario passed plain and cold after the typed inset change. Shadcn Clippy passed with warnings denied after the final hover and attachment changes. The full workspace check previously stopped on shared API snapshot drift and a concurrent chatcn compilation error.

The four-preset hover scenario first failed on Vega secondary, where the rendered fill had alpha 0.8. After switching Vega to the OKLCH mix, all four presets passed plain and cold through pointer entry and exit for primary, secondary, and link buttons. The initial measurement covered 69 cases with zero regressions. The run that exposed the accordion regression exited 1 with 68 cases, six binding regressions and two failed harness commands. Slice option mounts rose from 4,002 to 10,002 bindings at 1,000 rows and from 40,002 to 100,002 at 10,000 rows. Opening an accordion panel rose from 3 to 4 bindings. Docs navigation rose from 387 to 394, sorting from 406 to 571, and filtering from 1,197 to 1,692. A separate release run of `data_measure::open_accordion_panel` reproduced 0 setups, 0 unmounts, 4 bindings and 0 key reads, against the D142 limit of 3 bindings. The additional `content_bottom` binding mounted when a panel opened. The fix applies the inset through the existing part-frame helper inside the animated clip. The separate release and cold runs now record 0 setups, 0 unmounts, 3 bindings and 0 key reads. A boxed-frame test also measures the live bottom inset after a style switch. The other cases were relayed to the orchestrator.

The four-preset verdict covered 59 demos per preset across attachment, badge, button, marker, spinner, subagent and trace. All four targeted runs scored 100/100, with zero FAIL grades. SpinnerBadge, SpinnerButton, ButtonLoading and MarkerStatus scored 100 in each style. MarkerDemo scored 99.4 in each. A second replay with the vertical attachment change restored Lyra TraceStatus to 100. SubagentRunning scored 99.1 in that replay. After the DOCS-REACT fixture update, `trace+subagent/verdict.json` records 100 for both SubagentRunning and TraceStatus in Lyra and Vega. All four originally held Lyra spinner and trace floors are now satisfied. The docs and stress examples compiled together with `cargo check --locked -p shadcn --example docs --example stress`.

A badge with both icon slots marked and a later generic `padding_x(0)` reproduced a 0 px inset on each side. Applying the marked insets in `Badge::into_div`, as in Button, restored both to 6 px. The same scenario passed plain and cold, the docs and stress builds passed, and shadcn library Clippy passed with warnings denied. A fresh 14-specimen badge and spinner run in each of the four presets held all 56 floors. SpinnerBadge scored 100 throughout.

## Field values across the eight React sheets

Each cell gives the utility or utilities in the sheet pinned at `45bbf9ba`. Insets list media padding, then content-only horizontal and vertical padding. Content-only horizontal padding exceeds the media inset by 2 px in every size and style. `AttachmentInsets` therefore stores one named value per size. The Vega navigation link gap currently preserves the previous native 4 px value. Its sheet specifies 6 px.

| Field | Vega | Nova | Maia | Lyra | Mira | Luma | Rhea | Sera |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `toggle.small_glyph` (px) | 16 | 14 | 16 | 16 | 12 | 16 | 16 | 14 |
| `spacing.icon_sm_glyph` | size-4 | size-4 | size-4 | size-4 | size-3 | size-4 | size-4 | size-3.5 |
| `pagination.gap` | gap-1 | gap-0.5 | gap-1 | gap-0.5 | gap-0.5 | gap-1 | gap-1 | gap-1 |
| `pagination_step_inset` | pl-2 | pl-1.5 | pl-2 | pl-1.5 | pl-2 | pl-2 | pl-1.5 | pl-2 |
| `carousel_arrow_corner` | rounded-full | rounded-full | rounded-full | rounded-none | rounded-full | rounded-full | rounded-2xl | rounded-none |
| `attachment_media_corner` | rounded-lg | rounded-lg | rounded-xl | rounded-none | rounded-md | rounded-2xl | rounded-lg | rounded-none |
| `attachment_media_xs_corner` | rounded-md | rounded-md | rounded-lg | rounded-none | rounded-sm | rounded-xl | rounded-md | rounded-none |
| `attachment_insets.default (media all, content x, content y)` | p-2 / px-2.5 / py-2 | p-2 / px-2.5 / py-2 | p-2 / px-2.5 / py-2 | p-1.5 / px-2 / py-1.5 | p-1.5 / px-2 / py-1.5 | p-2 / px-2.5 / py-2 | p-2 / px-2.5 / py-2 | p-2.5 / px-3 / py-2.5 |
| `attachment_insets.sm (media all, content x, content y)` | p-1.5 / px-2 / py-1.5 | p-1.5 / px-2 / py-1.5 | p-1.5 / px-2 / py-1.5 | p-1 / px-1.5 / py-1 | p-1 / px-1.5 / py-1 | p-1.5 / px-2 / py-1.5 | p-1.5 / px-2 / py-1.5 | p-2 / px-2.5 / py-2 |
| `attachment_insets.xs (media all, content x, content y)` | p-1 / px-1.5 / py-1 | p-1 / px-1.5 / py-1 | p-1 / px-1.5 / py-1 | p-1 / px-1.5 / py-1 | p-1 / px-1.5 / py-1 | p-1 / px-1.5 / py-1 | p-1 / px-1.5 / py-1 | p-1.5 / px-2 / py-1.5 |
| `accordion.content_bottom` | pb-4 | pb-2.5 | pb-4 | pb-2.5 | pb-4 | pb-4 | pb-4 | pb-4 |
| `alert.icon_gap` | gap-x-2.5 | gap-x-2 | gap-x-2.5 | gap-x-2 | gap-x-1.5 | gap-x-2.5 | gap-x-2.5 | gap-x-2.5 |
| `alert.icon_top` | translate-y-0.5 | translate-y-0.5 | translate-y-0.5 | translate-y-0 | translate-y-0.5 | translate-y-0.5 | translate-y-0.5 | translate-y-0.5 |
| `alert.paragraph_gap` | mb-4 | mb-4 | mb-4 | mb-2 | mb-4 | mb-4 | mb-4 | mb-4 |
| `check.radio_gap` | gap-3 | gap-2 | gap-3 | gap-2 | gap-3 | gap-3 | gap-3 | gap-3 |
| `command.input_height` | h-8 | h-8 | h-9 | h-8 | h-8 | h-9 | h-8 | h-10 |
| `command.input_corner` | rounded-lg | rounded-lg | rounded-4xl | rounded-none | rounded-md | rounded-4xl | rounded-2xl | rounded-none |
| `command.corner` | rounded-xl | rounded-xl | rounded-4xl | rounded-none | rounded-xl | rounded-4xl | rounded-3xl | rounded-none |
| `command.input_start` | pl-2 | pl-2 | pl-3 | pl-2 | pl-2 | pl-3 | pl-2 | px-3 |
| `command.item_padding` | px-2 py-1.5 | px-2 py-1.5 | px-3 py-2 | px-2 py-2 | px-2.5 py-1.5 | px-3 py-2 | px-2 py-1.5 | px-3 py-2 |
| `command.heading_text` | text-xs font-medium | text-xs font-medium | text-xs font-medium | text-xs | text-xs font-medium | text-xs font-medium | text-xs font-medium | text-xs font-semibold uppercase tracking-wider |
| `command.heading_padding` | px-2 py-1.5 | px-2 py-1.5 | px-3 py-2 | px-2 py-1.5 | px-2.5 py-1.5 | px-3 py-2 | px-2 py-1.5 | px-3 py-2 |
| `command.combobox_label_padding` | px-2 py-1.5 | px-2 py-1.5 | px-3.5 py-2.5 | px-2 py-2 | px-2 py-1.5 | px-3 py-2.5 | px-2 py-1.5 | px-3 py-2 |
| `menubar.gap` | gap-1 | gap-0.5 | 0 | gap-0.5 | 0 | 0 | 0 | 0 |
| `menubar.padding` | p-1 | p-[3px] | p-1 | p-1 | p-1 | p-1 | p-[3px] | p-1 |
| `menubar.corner` | rounded-md | rounded-lg | rounded-4xl | rounded-none | rounded-lg | rounded-3xl | rounded-2xl | rounded-none |
| `nav.link_padding` | p-2 | p-2 | p-3 | p-2 | p-2 | p-3 | px-2.5 py-1.5 (inside content p-2) | p-3 |
| `nav.link_gap` | gap-1.5 | gap-2 | gap-1.5 | gap-2 | gap-1.5 | gap-1.5 | gap-2 | gap-1.5 |
| `sidebar.group_label` | text-xs font-medium | text-xs font-medium | text-xs font-medium | text-xs | text-xs | text-xs font-medium | text-xs font-medium | text-xs font-semibold uppercase tracking-wider |
| `sidebar.row_padding_x` | px-2 | px-2 | px-3 | px-2 | px-2 | px-3 | px-3 | px-3 |
| `sidebar.menu_button_sm` | h-7 | h-7 | h-8 | h-7 | h-7 | h-8 | h-7 | h-8 |
| `sidebar.menu_button_lg` | h-12 | h-12 | h-14 | h-12 | h-12 | h-14 | h-12 | h-14 |
| `sidebar.content_gap` | gap-2 | gap-0 | gap-2 | gap-0 | gap-0 | gap-2 | gap-2 | gap-2 |
| `sidebar.menu_gap` | gap-1 | gap-0 | gap-1 | gap-0 | gap-px | gap-0.5 | gap-0.5 | gap-0.5 |
| `tabs.trigger_padding` | px-2 py-1 | px-1.5 py-0.5 | px-2 py-1 | px-1.5 py-0.5 | px-1.5 py-0.5 | px-3 py-1 | px-1.5 py-0.5 | px-4 py-1.5 |

## Below-target docs fixtures (74)

| Page | Demo and score |
| --- | --- |
| avatar | AvatarDemo 0.0 |
| bubble | BubbleVariantsDemo 0.0, BubbleTooltipDemo 73.6, BubbleReactionsDemo 73.8, BubblePopoverDemo 74.4 |
| button-group | ButtonGroupNestedDemo 82.4, ButtonGroupInputGroupDemo 83.4, ButtonGroupWithSelectDemo 86.8, ButtonGroupWithDropdownMenuDemo 90.0 |
| calendar | CalendarDemo 0.0, CalendarNaturalLanguagePicker 0.0, CalendarPersianDemo 0.0, CalendarYearAndMonthSelector 0.0, CalendarDateAndTimePicker 97.4 |
| chart | ChartBarDemo 0.0, ChartDemo 0.0, ChartBarDemoAxis 5.1, ChartBarDemoTooltip 23.2, ChartBarDemoLegend 35.4 |
| chat | SuggestionDemo 68.1 |
| checkbox | CheckboxDemo 71.7 |
| code-block | CodeBlockMarkdownDemo 0.0, CodeBlockActionsDemo 94.2, CodeBlockRTLDemo 96.5, CodeBlockHeaderDemo 97.2, CodeBlockSizeDemo 98.0, CodeBlockTabsDemo 98.2, CodeBlockTypesetDemo 98.2, CodeBlockBasicDemo 98.7, CodeBlockLanguagesDemo 98.7, CodeBlockFloatingActionsDemo 98.9 |
| combobox | ComboboxMultipleDemo 0.0, ComboboxDemo 17.7 |
| command | CommandDemo 97.9 |
| context-menu | ContextMenuDemo 0.0 |
| empty | EmptyBackgroundDemo 74.7 |
| field | FieldChoiceCardDemo 62.3, FieldSliderDemo 63.6, FieldGroupDemo 96.5, FieldResponsiveDemo 96.6, FieldFieldsetDemo 97.7, FieldInputDemo 98.5 |
| form | InputForm 96.7 |
| input | InputWithButton 0.0 |
| input-group | InputGroupWithTooltip 0.0, InputGroupWithButtonGroup 89.2, InputGroupWithSpinner 95.1, InputGroupWithButton 95.6, InputGroupDemo 96.6, InputGroupWithTextarea 97.8 |
| input-otp | InputOTPFormDemo 0.0 |
| item | ItemGroupDemo 0.0, ItemSizeDemo 0.0 |
| kbd | KbdWithButton 92.3 |
| message | MessagePatternDemo 0.0, MessageDemo 90.9, MessageActionsDemo 97.4 |
| message-scroller | MessageScrollerOpeningPositionDemo 67.8, MessageScrollerVisibilityDemo 70.0, MessageScrollerScrollableDemo 75.9, MessageScrollerCommandsDemo 76.5, MessageScrollerPreviousContextDemo 84.4, MessageScrollerLoadHistoryDemo 88.1, MessageScrollerGroupChatDemo 94.0, MessageScrollerAnchoringDemo 97.4 |
| native-select | NativeSelectInvalidDemo 84.7 |
| navigation-menu | NavigationMenuDemo 0.0 |
| sidebar | SidebarDemo 93.6 |
| table | DataTableDemo 0.0 |
| terminal | TerminalErrorDemo 95.5 |
| textarea | TextareaDisabled 94.2 |
| toggle-group | ToggleGroupDemo 0.0, ToggleGroupDisabledDemo 0.0 |
| trace | TraceCommitDemo 89.8 |

## Below-target component candidates (61)

These rows have no fixture entry in the comparison map. Scores identify where to investigate.

| Page | Demo and score |
| --- | --- |
| alert | AlertDemo 95.2 |
| bubble | BubbleDemo 92.1 |
| button-group | ButtonGroupWithInputDemo 79.2 |
| chat | ChatDemo 74.7 |
| code-block | CodeBlockAnsiDemo 98.6 |
| empty | EmptyInputGroupDemo 97.7 |
| field | FieldDemo 98.7 |
| form | NativeSelectFormDemo 59.8, InputFormAutoAnimate 98.6 |
| form_formisch | FormischComplex 0.0, FormischDemo 15.4, FormischInput 51.1, FormischSwitch 53.7, FormischTextarea 54.4, FormischSelect 57.4, FormischCheckbox 90.7, FormischRadioGroup 93.7 |
| form_stepper | StepperForm 49.5 |
| form_tanstack | TanStackFormComplex 0.0, TanStackFormDemo 15.4, TanStackFormInput 51.1, TanStackFormSwitch 53.7, TanStackFormTextarea 54.4, TanStackFormSelect 57.4, TanStackFormCheckbox 90.7, TanStackFormRadioGroup 93.6 |
| form_vee | VeeValidateComplexDemo 0.0, VeeValidateDemo 15.4, VeeValidateInputDemo 51.1, VeeValidateSwitchDemo 53.7, VeeValidateTextareaDemo 54.4, VeeValidatePasswordDemo 56.2, VeeValidateSelectDemo 57.4, VeeValidateCheckboxDemo 90.7, VeeValidateRadioGroupDemo 93.7 |
| input | InputDisabled 96.8, InputWithLabel 97.0, InputWithText 97.1 |
| input-group | InputGroupWithCustomInput 87.9, InputGroupWithLabel 90.3, InputGroupWithDropdown 94.2, InputGroupWithIcon 95.5, InputGroupWithText 97.3 |
| kbd | KbdWithInputGroup 97.6, KbdGroupDemo 98.0 |
| marker | MarkerLinkButtonDemo 98.9 |
| message-scroller | MessageScrollerAnimationDemo 0.0, MessageScrollerDemo 74.8, MessageScrollerStreamingDemo 75.5 |
| number-field | NumberFieldCurrencyDemo 66.2, NumberFieldDecimalDemo 78.7, NumberFieldDemo 80.3, NumberFieldPercentageDemo 80.5, NumberFieldDisabledDemo 86.0 |
| prompt-input | ModelSelectorDemo 64.4, PromptInputDemo 64.4 |
| spinner | SpinnerInputGroupDemo 98.6 |
| table | TableDemo 90.9 |
| tabs | TabsDemo 96.6 |
| test-results | TestResultsDemo 97.1 |
| trace | TraceStaticDemo 98.5 |

## Lyra comparator audit

The reason for each of the 57 old-to-corrected drops is “comparator background fix (old corner sample was a border colour)”. The old corner RGB appears below. The uncropped page sample was white in every case. The corrected score predates the docs fixture and spinner changes. The final column includes them. For CommandDemo the correction exposed a 768 px native wrapper around a 384 px reference. After the fixture migration both measure 384 × 284 px.

| Page | Demo | Old → corrected | Final | Old crop corner |
| --- | --- | --- | --- | --- |
| button | ButtonWithIcon | 99.8 → 95.5 | 100.0 | `#E5E5E5` |
| button | ButtonLoading | 82.5 → 0.0 | 100.0 | `#F2F2F2` |
| button | ButtonSize | 95.8 → 0.0 | 100.0 | `#E5E5E5` |
| button-group | ButtonGroupSizeDemo | 100.0 → 79.1 | 100.0 | `#E5E5E5` |
| button-group | ButtonGroupNestedDemo | 82.6 → 0.0 | 82.4 | `#E5E5E5` |
| button-group | ButtonGroupWithInputDemo | 99.5 → 79.2 | 79.2 | `#E5E5E5` |
| button-group | ButtonGroupWithDropdownMenuDemo | 100.0 → 90.0 | 90.0 | `#E5E5E5` |
| button-group | ButtonGroupInputGroupDemo | 99.5 → 83.4 | 83.4 | `#E5E5E5` |
| button-group | ButtonGroupWithSelectDemo | 99.2 → 65.1 | 86.8 | `#E5E5E5` |
| calendar | DatePickerDemo | 98.7 → 0.0 | 100.0 | `#E5E5E5` |
| code-block | CodeBlockHeaderDemo | 99.6 → 94.1 | 97.2 | `#E5E5E5` |
| code-block | CodeBlockBasicDemo | 98.1 → 60.0 | 98.7 | `#E5E5E5` |
| code-block | CodeBlockLineNumbersDemo | 100.0 → 99.2 | 99.6 | `#E5E5E5` |
| code-block | CodeBlockDiffDemo | 97.2 → 91.1 | 99.9 | `#E5E5E5` |
| code-block | CodeBlockFloatingActionsDemo | 99.6 → 93.2 | 98.9 | `#E5E5E5` |
| code-block | CodeBlockSizeDemo | 99.7 → 94.5 | 98.0 | `#E5E5E5` |
| code-block | CodeBlockWrapDemo | 99.9 → 99.2 | 100.0 | `#E5E5E5` |
| code-block | CodeBlockHighlightedLinesDemo | 98.6 → 90.4 | 100.0 | `#E5E5E5` |
| code-block | CodeBlockStartLineDemo | 98.8 → 78.1 | 100.0 | `#E5E5E5` |
| code-block | CodeBlockDemo | 99.0 → 96.3 | 99.2 | `#E5E5E5` |
| code-block | CodeBlockActionsDemo | 97.8 → 67.9 | 94.2 | `#E5E5E5` |
| code-block | CodeBlockAnsiDemo | 99.9 → 98.5 | 98.6 | `#E5E5E5` |
| code-block | CodeBlockLanguagesDemo | 99.9 → 96.8 | 98.7 | `#E5E5E5` |
| code-block | CodeBlockShowMoreDemo | 96.1 → 45.2 | 99.8 | `#E5E5E5` |
| code-block | CodeBlockShowMoreScrollDemo | 96.1 → 45.2 | 99.8 | `#E5E5E5` |
| code-block | CodeBlockTabsDemo | 98.6 → 82.6 | 98.2 | `#F5F5F5` |
| combobox | ComboboxDemo | 98.1 → 17.7 | 17.7 | `#E5E5E5` |
| combobox | ComboboxMultipleDemo | 98.2 → 0.0 | 0.0 | `#E5E5E5` |
| command | CommandDemo | 99.6 → 0.0 | 97.9 | `#E5E5E5` |
| input-group | InputGroupWithIcon | 99.8 → 95.5 | 95.5 | `#E5E5E5` |
| input-group | InputGroupWithText | 99.9 → 97.3 | 97.3 | `#E5E5E5` |
| input-group | InputGroupWithButton | 99.8 → 95.6 | 95.6 | `#E5E5E5` |
| input-group | InputGroupWithLabel | 94.8 → 90.3 | 90.3 | `#E5E5E5` |
| input-group | InputGroupWithDropdown | 99.7 → 94.2 | 94.2 | `#E5E5E5` |
| input-group | InputGroupWithSpinner | 99.4 → 95.1 | 95.1 | `#E5E5E5` |
| input-group | InputGroupWithTextarea | 99.9 → 97.8 | 97.8 | `#E5E5E5` |
| input-group | InputGroupWithButtonGroup | 99.4 → 89.2 | 89.2 | `#E5E5E5` |
| input-group | InputGroupWithCustomInput | 99.5 → 87.9 | 87.9 | `#E5E5E5` |
| input-otp | InputOTPDemo | 99.3 → 0.0 | 100.0 | `#E5E5E5` |
| item | ItemDemo | 100.0 → 99.9 | 99.9 | `#E5E5E5` |
| item | ItemAvatarDemo | 100.0 → 99.9 | 99.9 | `#E5E5E5` |
| kbd | KbdDemo | 100.0 → 99.3 | 99.3 | `#F5F5F5` |
| kbd | KbdWithButton | 83.3 → 0.0 | 92.3 | `#E5E5E5` |
| kbd | KbdWithInputGroup | 99.8 → 97.6 | 97.6 | `#E5E5E5` |
| kbd | KbdWithTooltip | 84.3 → 63.0 | 100.0 | `#E5E5E5` |
| menubar | MenubarDemo | 100.0 → 0.0 | 100.0 | `#E5E5E5` |
| native-select | NativeSelectDemo | 100.0 → 99.8 | 99.8 | `#E5E5E5` |
| native-select | NativeSelectDisabledDemo | 99.3 → 0.0 | 100.0 | `#F2F2F2` |
| native-select | NativeSelectInvalidDemo | 99.3 → 76.1 | 84.7 | `#E7000B` |
| resizable | ResizableDemo | 99.3 → 0.0 | 99.3 | `#E5E5E5` |
| select | SelectDemo | 99.8 → 40.1 | 100.0 | `#E5E5E5` |
| select | SelectScrollable | 99.8 → 0.0 | 100.0 | `#E5E5E5` |
| spinner | SpinnerBadgeDemo | 89.6 → 59.1 | 100.0 | `#171717` |
| textarea | TextareaDemo | 100.0 → 99.3 | 99.3 | `#E5E5E5` |
| toggle | ToggleDemo | 83.7 → 0.0 | 100.0 | `#E5E5E5` |
| toggle | ToggleOutlineDemo | 98.5 → 0.0 | 100.0 | `#E5E5E5` |
| toggle-group | ToggleGroupDemo | 99.0 → 0.0 | 0.0 | `#E5E5E5` |
