# STY-NOVA review handoff

The Nova preset is available in the docs style picker. Its mounted switch scenario checks geometry and zero setups or unmounts. The scenario, select tests, field spacing tests and field editor state test pass plain and cold. The range-calendar selection scenario also passes both ways.

## Review handoff

- The preset is `shadcn::design::NOVA`. Shared component changes also set the relevant values in `VEGA`, `MAIA` and `LYRA`. The table below gives the values for all eight sheets, including the four future presets. [Field inventory](#eight-style-field-inventory)
- The public API snapshot needs `NOVA`, `Leading::Snug`, the listed design fields and their builders, `QuestionnaireParts`, `AddonKey`, the avatar builders, and `InputGroupControl::read_only`. The orchestrator owns the combined snapshot. [Avatar and input group](#avatar-and-input-group)
- The light survey sets Nova’s aggregate floor to 87. Each of its 389 rows has a measured floor. After the focused updates, 264 reach 99 and 125 fall below it. The ledger records each below-target score, its mapped specimen and the measured bounds. [Aggregate floor](../../crates/shadcn/verdict/floor.tsv) · [Per-demo baseline](../../crates/shadcn/verdict/baseline/nova.tsv) · [Below-target scores](sty-nova-react-below-99.tsv)

## Round-two verification

Before the fixes, the narrow-trigger test measured a 128 px popup against the expected 144 px. The small avatar initials resolved to 16 px and black against 12 px and the palette’s muted foreground. Both tests failed in plain and cold builds. [Independent review](sty-nova-review-codex.md)

The popup now reads `SelectParts::min_width` on its own node. The 80 px trigger scenario measures the open popup at 144 px in Vega, 128 px after changing just the minimum and 144 px again in Nova. Its node ID, setup count and unmount count hold across the switches. Mira’s upstream minimum is 128 px. All seven other sheets specify 144 px.

The fallback now reads the theme’s extra-small type step for a small avatar and the small step for default and large avatars. The light and dark scenario verifies both text size and the resolved muted foreground. All five select tests and all three avatar tests passed plain and cold.

The 32 select, avatar, empty, item, message, combobox and sidebar specimens scored 93/100 in each of Vega and Nova. All 64 per-demo floors held. Each style’s three select demos scored 100 and AvatarDemo scored 98.8. Two combobox examples in each style still had absolute FAIL grades. The shared docs build raised six Nova floors, with AvatarDemo 0 → 98.8, EmptyBackgroundDemo 0 → 100, ItemGroupDemo 0 → 100, ItemSizeDemo 0 → 100, MessagePatternDemo 0 → 96.0 and SidebarDemo 94.5 → 94.6. [Vega capture](../../target/shadcn-verdict/vega/select+avatar+empty+item+message+combobox+sidebar/verdict.json) · [Nova capture](../../target/shadcn-verdict/nova/select+avatar+empty+item+message+combobox+sidebar/verdict.json)

STY-MAIA’s reaction-button fix improved BubbleReactionsDemo from 76.2 to 99.1, BubblePopoverDemo from 77.0 to 100 and BubbleTooltipDemo from 76.7 to 100 against the same references. Their focused Nova scores now set those three floors. [Reaction capture](../../target/shadcn-verdict/maia/reaction-empty-nova/verdict.json)

## D185 verdict

The full survey scored **87/100 across 389 light demos** with the corrected comparator. The capture judged all 323 mapped React examples and 66 Vue fallbacks. 258 demos reached 99. Of the 131 below 99 at capture time, 76 had documented fixture differences, 24 were Vue form fallbacks affected by FieldLabel, 2 had approved differences, and 29 were other component comparisons. The verdict recorded 322 PASS, 8 WARN, 55 FAIL and 4 BETTER grades. [Full survey](../../target/shadcn-verdict/nova/all/verdict.json) · [389 per-demo floors](../../crates/shadcn/verdict/baseline/nova.tsv)

The comparator now samples the gallery background outside the specimen. Sampling a border or fill at the corner of a crop could count surrounding whitespace as ink. Compared with the previously approved floors, 3 scores fell, 119 rose and 267 held. The same capture includes docs fixture updates, including the toggle icon size. The full per-demo baseline comparison passed for all 389 rows. [Three decreased scores, old → new](sty-nova-comparator-drops.tsv)

ToggleGroupSmallDemo scored 100.0 after the docs fixture explicitly sized its icons at 16 px to match Vue. The 07:13 focused code-block capture restored the earlier Height, ShowMore, ShowMoreScroll and RTL regressions. The orchestrator also approved the InputGroupWithSpinner floor change from 97.8 to 94.3 after the editable fixture correction described below.

Six code-block floors were measured during a mid-edit capture at 02:17. The orchestrator approved the following stable measurements. Each meets or exceeds the first D185 Nova baseline.

| Demo | Provisional → stable | Reason |
|---|---:|---|
| CodeBlockHeaderDemo | 95.8 → 92.9 | mid-edit capture |
| CodeBlockSizeDemo | 96.4 → 93.8 | mid-edit capture |
| CodeBlockDemo | 96.1 → 96.0 | mid-edit capture |
| CodeBlockActionsDemo | 69.0 → 68.0 | mid-edit capture |
| CodeBlockAnsiDemo | 100.0 → 97.7 | mid-edit capture |
| CodeBlockTypesetDemo | 71.3 → 71.1 | mid-edit capture |

The Animation specimen mounts an empty state. The native card and wrapper are 384 px wide, and both renderers measure the description at about 323 px. In Chrome, changing only CardHeader’s `container-type` from `inline-size` to `normal` and back gives card widths of 371.390625, 384 and 371.390625 px. The native header is a normal grid. The missing inline-size containment is filed under POST-RELEASE. [Issue ledger](../issues.tsv)

All five number fields measure 188 × 50 px on both sides. At 2× scale, moving the native editor text crop down two physical pixels minimizes the grayscale difference for each demo. For the currency field, the sum of absolute differences falls from 197,362 to 43,044. The existing S9D issue tracks the one-logical-pixel input baseline discrepancy. [Issue ledger](../issues.tsv)

## Avatar and input group

The eight upstream avatar sheets share 24, 32 and 40 px frames and 8, 10 and 12 px status dots. Small dots hide the glyph. The other two sizes center an 8 px glyph. The count uses the group’s avatar size, a half-diameter glyph, muted palette roles and the body text role. In a group with both small and large avatars, the small size takes precedence. The two part scenarios passed plain and cold, including a mounted Vega-to-Lyra switch for the count label.

The public additions are `AvatarSize`, `avatar_sized`, `AvatarParts::badge`, `AvatarBadge::icon`, `avatar_group` and `AvatarGroupParts::{avatar,count}`. The badge accepts a builder closure and supports the standard `Styled` background setters. Existing `avatar(...)` callers use the default size.

All seven Vega avatar and empty-page captures met their per-demo floors. The native PNGs for AvatarDemo, EmptyAvatarDemo and EmptyAvatarGroupDemo were byte-identical before and after the API change. Six of the seven captures matched byte-for-byte. EmptyBackgroundDemo, which contains a notification card, changed pixels during the shared build and scored 0 both times. The existing avatar load-status scenario passed plain and cold.

`InputGroupControl::read_only` forwards a fixed or bound value to the underlying input or textarea. The React clipboard example uses the native read-only attribute, and all eight sheets keep the ordinary control appearance. The plain and cold scenarios verified keyboard focus, text selection, blocked typing and deletion, and editing the selected text after unlocking the same field. [React clipboard fixture](../../references/shadcn-ui/apps/v4/registry/new-york-v4/examples/input-group-button.tsx)

The migrated docs clipboard field retained focus and its empty value when the inspector sent text. Vega’s input-group page scored 97/100 and all 11 rows passed their floors. The clipboard specimen, InputGroupWithButton, scored 96.8.

## Historical Vue verdict

The light run on all 389 Vue demos at `d1bf1b3` improved from 79 to 98. The initial pass had 162 raw scores below 99 and the final Vue pass had 84. The table below preserves those final scores.

All 114 affected Vega demos met their existing per-demo floors against archived Vue references, with an aggregate of 99 and zero FAIL. SelectDemo, SelectScrollable and CalendarRangeDemo each scored 100. The React select examples specify widths of 192 and 256 px where the Vue demos specify 180 and 280 px. [Vega results](../../target/shadcn-verdict/vega/sty-nova-vue/verdict.json)

All six breadcrumb demos reached 100. FieldResponsive rose to 99.3 at 768 × 338. The standalone calendar reads its design padding. The range calendar keeps the upstream fixed 12 px padding and scored 99.6. Each of the two calendar heading selects is one pixel narrower than Chrome, which rounds its widest option up to a whole logical pixel.

Five docs bindings changed. The number form reads the field gap in [form.rs](../../crates/shadcn/examples/docs/pages/form.rs#L235). The bordered header and footer in [form_cards.rs](../../crates/shadcn/examples/docs/pages/form_cards.rs#L164) and [form_vee.rs](../../crates/shadcn/examples/docs/pages/form_vee.rs#L142) read card padding. All three use 24 px card padding or 12 px field gap in Vega, and 16 px or 8 px in Nova.

The approved composer difference is recorded for Nova and Lyra. In both styles, an empty draft dims Send while the editor and remaining controls retain their contrast. The reference dims the whole group.

## FieldLabel under D185

FieldLabel now uses the label role's line height. A plain and cold regression scenario checks the default Vega role and a custom snug role. The Vega run covered 55 demos including a successful retry of the five input-otp references. All 20 React demos met their floors. FieldDemo improved from 0.0 to 98.6, with both implementations measuring 448 × 681. Of 35 Vue fallback demos, 24 decreased because their FieldLabel adds snug leading. Changing the text height moves the following fields through the rest of the form.

### For the docs migration

The framework-specific forms are candidates for the React Hook Form and TanStack Form examples in the Radix registry. These are the measured Vue fallback differences.

| Vega fallback page | Demo and previous → current score |
|---|---|
| form | NativeSelectFormDemo 99.9 → 66.2 |
| form_formisch | FormischDemo 97.6 → 2.6, FormischInput 99.9 → 41.6, FormischTextarea 99.9 → 45.1, FormischSelect 99.8 → 47.1, FormischSwitch 100.0 → 43.4, FormischCheckbox 97.3 → 20.8, FormischComplex 99.9 → 0.0 |
| form_stepper | StepperForm 99.9 → 39.8 |
| form_tanstack | TanStackFormDemo 97.6 → 2.6, TanStackFormInput 99.9 → 41.6, TanStackFormTextarea 99.9 → 45.1, TanStackFormSelect 99.8 → 47.1, TanStackFormSwitch 100.0 → 43.4, TanStackFormCheckbox 97.3 → 20.8, TanStackFormComplex 99.9 → 0.0 |
| form_vee | VeeValidateDemo 97.6 → 2.6, VeeValidateInputDemo 99.9 → 41.6, VeeValidateTextareaDemo 99.9 → 45.1, VeeValidateSelectDemo 99.8 → 47.1, VeeValidateSwitchDemo 100.0 → 43.4, VeeValidateCheckboxDemo 97.3 → 20.8, VeeValidateComplexDemo 99.9 → 0.0, VeeValidatePasswordDemo 99.5 → 51.4 |

Replacing the affected 55 results in the D185 389-demo Vega control moves its mean from 73.59 to 69.67 (rounded floor 70). This calculation reuses the control's scores for the other 334 demos.

## Select and input groups

Select content builds one GUI preset for option padding, gap and radius. Its viewport supplies the item text role. Groups, conditional options, keyed lists and dynamic views share the preset. The open-select scenario changes vertical padding by 4 px, checks that the row grows by 8 px and keeps its node ID, and also verifies the popup's ring. All four select scenarios passed plain and cold.

The round-one release select benchmark counted 4,002 bindings at 1,000 options and 40,002 bindings at 10,000. Under D190, the first mounted user evaluates the row preset’s three bound setters once. The focused release rerun measured 4,005 and 40,005 with zero setups and zero unmounts. The extra 9,000 options account for exactly 36,000 bindings. The shared preset adds zero bindings per additional row. [D190](../decisions.tsv) · [Measured budgets](measures.tsv)

Nova and Lyra's React sheets pair a distinct disabled fill with 50% opacity on input groups containing a disabled editor. Vega, Maia, Mira, Luma, Rhea and Sera omit both. The frame reads this derivation when its editor or group is disabled. A disabled addon button alone retains the frame's normal contrast. The live scenario passed plain and cold across the four implemented styles.

Two input-group examples now set a scoped theme radius, 16 px for the dropdown and 9,999 px for the button example. The editor and buttons resolve their own corners inside the scope. The Nova docs page's input, focus and addon-click script passed plain and cold. [Input-group specimens](../../crates/shadcn/examples/docs/pages/input_group.rs)

InputGroupWithDropdown scored 92.9 after the radius correction, previously 93.1. The browser reference image is identical. All 792 changed native pixels moved closer to the reference and the number of pixels outside tolerance stayed at 917. The union of non-background pixels shrank from 13,236 to 12,928, increasing the fraction outside tolerance from 6.93% to 7.09%. The approved floor records 92.9. [Scorer issue](../issues.tsv)

InputGroupWithSpinner now accepts input in all four editors, matching React. Vega improved from 84.7 to 94.7. Nova scored 94.3. Its total absolute grayscale error fell from 2,787,546 to 570,597 against the identical 384 × 176 reference. Each of the four remaining editor-text differences aligns best with a two-physical-pixel shift, consistent with S9D. SpinnerInputGroupDemo rose from 98.5 to 98.7. Both composer examples held at 62.4. All 23 Vega input-group, spinner and composer demos met their floors. [Resolved fixture](../../crates/shadcn/verdict/react/demo-diff.tsv)

Input-group addon keys now read `InputGroupParts::addon_key`. Vega, Nova and Lyra specify the muted fill and 4 px horizontal padding. Maia specifies muted-foreground at 10% opacity and 6 px padding. The keycap resolves the fill against the current theme. Mira, Luma, Rhea and Sera’s values are recorded for their ports. [Eight-sheet inventory](styles-fields.md)

The addon-key scenario passed plain and cold. A 30 px child measured 38 px wide inside Vega, Nova and Lyra keys, and 42 px inside the Maia key. The key kept its node ID, and its fill followed Maia through a light-to-dark switch. Maia’s KbdWithInputGroup improved from 95.8 to 97.3 at the same 320 × 36 bounds.

All 11 keyboard and empty-state examples met their per-demo floors in each of Vega, Nova and Maia. Their KbdWithInputGroup scores were 97.2, 97.1 and 97.3 respectively. EmptyInputGroupDemo scored 99.8, 99.9 and 99.8. These captures used the built release docs executable, the pinned browser clock, and the standard capture, scoring and baseline comparison commands while a concurrent GUI paint edit prevented a fresh build.

After the verdict background-sampling fix, BadgeSecondary, BadgeDestructive, BadgeOutline and ProgressDemo each scored 100 again in Nova. All five rows on the badge and progress pages met their floors.

## Workspace checks

`python3 tools/score.py --measure` exited 0 at 02:21. All 72 cases ran, with zero regressions and zero failed commands. The focused release select harness also reproduced the 4,002 and 40,002 binding targets. All three Vega select demos held their D185 per-demo floors.

`cargo check --locked -p shadcn --all-targets` and library Clippy passed after the component changes. All-target Clippy initially found four diagnostics in the docs chart example. After the chart update, the round-two all-target Clippy run exited 0. The earlier `tools/check.sh` run exited 1. Its workspace build passed. The snapshot awaited the coordinated API refresh, and the run also found fmt/clippy failures in concurrent chatcn, sidebar and GUI reproduction changes. Its four legacy-site matches were in chatcn's json_viewer.rs.

## Eight-style field inventory

STY-NOVA added the `NOVA` const and updated `VEGA`, `MAIA` and `LYRA` for shared components. The table gives the sheet values for every style, including the four awaiting implementation.

The following values come from the React sheets at `45bbf9ba`. Dimensions are logical pixels. Corner names match the upstream radius tokens. The addon key was approved under D186. STY-SHAPE owns consolidation of the earlier fields. [React sheets](../../references/shadcn-ui/apps/v4/registry/styles)

| Field | Vega | Nova | Maia | Lyra | Mira | Luma | Rhea | Sera |
|---|---|---|---|---|---|---|---|---|
| Density.breadcrumb_gap, wide viewport | 10 | 6 | 10 | 6 | 6 | 10 | 10 | 10 |
| Density.breadcrumb_item_gap | 6 | 4 | 6 | 4 | 4 | 6 | 6 | 6 |
| Density.field_gap | 12 | 8 | 12 | 8 | 8 | 12 | 12 | 12 |
| Density.field_set_gap | 24 | 16 | 24 | 16 | 16 | 24 | 24 | 24 |
| Density.legend_margin | 12 | 6 | 12 | 10 | 8 | 12 | 12 | 12 |
| TextRoles.field_legend | base | base | base | sm | sm | base | base | xs |
| ChoiceCardParts.corner | md | lg | xl | none | md | 2xl | 2xl | none |
| Field.file_button_height | 28 | 24 | 28 | 24 | 24 | 28 | 24 | 28 |
| Elevation.number_field, Vue fallback using cn-input | xs¹ | none | none | none | none | none | none | none |
| InputGroupParts.addon_y | 6 | 6 | 8 | 6 | 8 | 8 | 6 | 8 |
| InputGroupParts.kbd_corner | radius − 5 | radius − 5 | 4xl | none | sm − 2 | 3xl | 2xl | none |
| InputGroupParts.addon_key (fill, padding_x) | muted, 4 | muted, 4 | muted-foreground/10, 6 | muted, 4 | muted-foreground/10, 4 | muted-foreground/10, 6 | muted-foreground/10, 6 | muted-foreground/10, 6 |
| SelectParts.min_width | 144 | 144 | 144 | 144 | 128 | 144 | 144 | 144 |
| SelectParts.small_corner | md | min(md, 10) | 4xl | none | md | 3xl | 2xl | none |
| SelectParts.label_y | 6 | 4 | 10 | 8 | 6 | 10 | 4 | 8 |
| SelectParts.item_gap | 8 | 6 | 10 | 8 | 8 | 10 | 8 | 10 |
| QuestionnaireParts.corner | md | lg | 4xl | none | xl | 3xl | 2xl | none |
| QuestionnaireParts.root_gap | 24 | 16 | 24 | 16 | 16 | 24 | 24 | 24 |
| QuestionnaireParts.item_gap | 20 | 16 | 20 | 16 | 12 | 20 | 20 | 20 |
| QuestionnaireParts.choices_gap | 12 | 8 | 12 | 8 | 6 | 12 | 12 | 12 |
| QuestionnaireParts.choice_gap | 12 | 10 | 12 | 10 | 10 | 10 | 12 | 12 |
| QuestionnaireParts.padding, x × y | 16 × 14 | 12 × 10 | 16 × 14 | 12 × 10 | 12 × 10 | 16 × 12 | 16 × 12 | 16 × 16 |
| QuestionnaireParts.content_gap | 4 | 2 | 4 | 2 | 2 | 4 | 4 | 4 |
| QuestionnaireParts.title | base/600 | base/500 snug | base/600 | sm/500 | sm/600 | base/600 | base/600 | xs/600 uppercase wide |
| QuestionnaireParts.shortcut_corner | md | md | full | none | sm | full | full | none |
| QuestionnaireParts.shortcut_size | 20 | 20 | 20 | 16 | 16 | 20 | 20 | 20 |
| QuestionnaireParts.action_gap | 8 | 8 | 8 | 6 | 6 | 8 | 8 | 8 |
| QuestionnaireParts.shadow | xs | none | none | none | none | none | none | none |
| QuestionnaireParts.rest | clear, dark input/20 | clear, dark input/20 | clear² | clear | clear | clear | clear | clear |
| QuestionnaireParts.hover | muted/50 | muted/50 | input/40 | muted/50 | input/40 | input/40 | input/40 | muted/50 |
| QuestionnaireParts.checked | muted | muted | primary/10 | muted | primary/10 | primary/10 | primary/10 | primary/5, dark primary/10 |
| QuestionnaireParts.checked_border | primary/40 | primary/40 | primary/40 | foreground/30 | primary/40 | primary/40 | primary/40 | primary/30, dark primary/20 |
| QuestionnaireParts.shortcut_fill | background | background | background/80 | background | background/80 | background/80 | background/80 | background |

¹ The existing Vega number field uses ShadowStep::Sm. The focused Vega verdict put all five number-field demos back at their prior floors with this value.

² The Vue Maia sheet uses input/20 for the resting choice. The React Maia sheet omits its background. The React rebaseline should verify the difference when Maia switches reference.

Leading::Snug resolves to 1.375 from the theme scale. Nova uses it for card titles and questionnaire titles.

## Vue scores below 99

The final Vue capture set has 84 raw scores below 99 over 389 judged demos. The table preserves the scores when D185 replaces the local verdict directories. Grades reflect the exception list at the time of scoring.

| Page | Demo and score |
|---|---|
| bubble | BubbleReactionsDemo 91.3, BubblePopoverDemo 91.9, BubbleTooltipDemo 91.9 |
| button | ButtonLoading 67.6, ButtonWithIcon 98.3 |
| button-group | ButtonGroupInputGroupDemo 91.7, ButtonGroupWithInputDemo 94.2, ButtonGroupWithSelectDemo 98.0, ButtonGroupNestedDemo 98.7 |
| calendar | CalendarDemo 84.9, CalendarYearAndMonthSelector 86.4, CalendarNaturalLanguagePicker 95.7 |
| chart | ChartDemo 64.8 |
| chat | SuggestionDemo 80.5, CheckpointDemo 93.9 |
| code-block | CodeBlockTraceDemo 95.3, CodeBlockRTLDemo 95.6, CodeBlockActionsDemo 96.2, CodeBlockTabsDemo 97.4, CodeBlockFloatingActionsDemo 98.3, CodeBlockHeaderDemo 98.3, CodeBlockLanguagesDemo 98.3, CodeBlockWrapDemo 98.5, CodeBlockBasicDemo 98.7 |
| combobox | ComboboxTimezoneDemo 89.7 |
| command | CommandDemo 54.3 |
| empty | EmptyAvatarDemo 97.5, EmptyOutlineDemo 97.9 |
| field | FieldGroupDemo 96.4 |
| form | NumberFieldFormDemo 98.0, InputFormAutoAnimate 98.3 |
| form_formisch | FormischCheckbox 97.4, FormischDemo 97.6, FormischArray 97.8 |
| form_tanstack | TanStackFormCheckbox 97.4, TanStackFormDemo 97.6, TanStackFormArray 98.6 |
| form_vee | VeeValidateCheckboxDemo 97.4, VeeValidateDemo 97.6, VeeValidateArrayDemo 97.8 |
| input | InputWithLabel 96.3, InputDemo 97.4, InputWithText 97.7, InputWithButton 98.6 |
| input-group | InputGroupDemo 84.1, InputGroupWithDropdown 93.1, InputGroupWithTooltip 93.3, InputGroupWithIcon 94.8, InputGroupWithButton 96.5, InputGroupWithText 97.1, InputGroupWithLabel 98.6, InputGroupWithSpinner 98.7 |
| item | ItemVariantDemo 98.7 |
| kbd | KbdWithInputGroup 97.1, KbdGroupDemo 97.9 |
| message | MessagePatternDemo 95.2, MessageActionsDemo 97.3 |
| message-scroller | MessageScrollerAnimationDemo 16.8, MessageScrollerScrollableDemo 57.3, MessageScrollerLoadHistoryDemo 66.8, MessageScrollerOpeningPositionDemo 70.2 (BETTER), MessageScrollerPreviousContextDemo 73.5 (BETTER), MessageScrollerVisibilityDemo 74.7, MessageScrollerGroupChatDemo 79.5, MessageScrollerAnchoringDemo 81.5, MessageScrollerDemo 81.7, MessageScrollerStreamingDemo 88.3, MessageScrollerCommandsDemo 90.0 |
| native-select | NativeSelectInvalidDemo 94.5 |
| number-field | NumberFieldCurrencyDemo 90.9, NumberFieldDecimalDemo 95.7, NumberFieldPercentageDemo 96.7, NumberFieldDemo 97.5, NumberFieldDisabledDemo 98.3 |
| plan | TaskDemo 96.5 |
| prompt-input | ModelSelectorDemo 62.4 (BETTER), PromptInputDemo 62.4 (BETTER) |
| spinner | SpinnerButtonDemo 74.9, SpinnerEmptyDemo 98.2, SpinnerInputGroupDemo 98.5 |
| tabs | TabsDemo 96.7 |
| terminal | TerminalDemo 95.5 |
| test-results | TestResultsDemo 97.3 |
| toggle | ToggleSmallDemo 51.9 |
