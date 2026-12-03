# DOCS-REACT: the gallery fixtures follow their React examples (D185, 2026-12-03)

**Why.** Verdict now judges each gallery fixture against its mapped shadcn React Radix example. Most demos
below 99 in every style come from authored content that differs from React, not from the component:
- `crates/shadcn/verdict/react/demo-diff.tsv` lists 164 fixtures, with what differs and the native source line;
- the Vue-fallback forms (FieldLabel and the framework forms: Formisch, TanStack, Vee, stepper) are about 24 more.

The style tasks can't reach 99 while the fixture is a different example.

**Goal.** Every fixture in `demo-diff.tsv` renders the same example as React: the same content, width, default state
and composition. The demo then measures the component, not the fixture. Where React has a form example, the Vue-fallback
forms are remapped to it in `react/demos.tsv`, and the fixture follows it.

## Deliver
1. Rewrite each listed fixture in `crates/shadcn/examples/docs/pages/` to match its React example. Read the
   `.tsx` in `crates/shadcn/verdict/react/.shadcn-ui`.
   - Use the components' public API only. A gap in the component (a missing prop or variant) is not patched here;
     list it in the report for the owning style task.
   - Use run-once and `Lay` as the rest of the docs do. No new per-row work: `score.py --measure` exits 0.
2. Remap the Vue-fallback forms to their React form examples where one exists, in `react/demos.tsv`, and keep
   `map.test.mjs` green. If none exists, the Vue mapping stays.
3. Remove each migrated row from `demo-diff.tsv`. Keep rows that can't match, with the reason.
4. **Rebaseline.** Run vega over the changed pages (`VERDICT_PORT=5700`). A migrated demo must rise. Update
   `baseline/vega.tsv` per row, noting old → new. Report the rows that changed, so the orchestrator can tell the
   style tasks to rescore nova, maia and lyra.
5. Docs scenario tests (`cargo test -p shadcn --example docs`) pass plain and with `GUI_COLD_CHECK=1`. Update
   any test that pinned the old content.

Work page by page, largest score gain first. Check `df -h /Volumes/Build` before full runs, and delete PNGs after
recording.

**Lane: port, cap 2, one Codex review.** Claims:
- `crates/shadcn/examples/docs/pages`;
- `crates/shadcn/examples/docs/showcase_tests.rs` and `crates/shadcn/examples/docs/showcase_tests`;
- `crates/shadcn/verdict/react/demo-diff.tsv` and `crates/shadcn/verdict/react/demos.tsv`;
- this brief.

`baseline/vega.tsv` is shared: small Edit hunks only.

**Concurrency.** The style engineers (STY-NOVA, STY-MAIA, STY-LYRA) make one-line hunks in pages, replacing a
hardcoded vega value with a Design read. Re-read a file just before each edit, and never rewrite a whole file
over their hunks. Don't edit `crates/shadcn/src`, `crates/gui`, `examples/docs/motion_check.rs` or `verdict.rs`.
Don't commit.

## Engineer checkpoint, round 1

Vega scores below come from port 5700. Closed-state captures do not measure the contents of an open overlay.

| Page | Fixture and Vega score |
| --- | --- |
| Accordion | AccordionDemo 0 → 99 |
| Alert | AlertDemo and AlertDestructive 0 → 100 |
| Aspect Ratio | AspectRatioDemo 0 → 100 |
| Attachment | AttachmentDemo 99.8 → 99.9. AttachmentGroupDemo held 99.6. |
| Badge | BadgeDemo 0 → 100 |
| Breadcrumb | BreadcrumbDemo 0 → 100. BreadcrumbCustomSeparatorDemo and BreadcrumbDropdownDemo 94.8 → 100. |
| Button | ButtonDefault 69 → 100. ButtonSize 0 → 100. ButtonLoading 0 → 51.4 → 100 after marking both spinners inline-start. ButtonWithIcon 94.2 → 100 using the pinned example’s Tabler GitBranch. GUI-MOTION-END supplied the fresh 100 captures. |
| Card | CardDemo 3 → 99.5 |
| Dialog | DialogDemo and DialogCloseButton held 100. The changes affect their open panels. |
| Input | InputDemo 0 → 99.4. InputDisabled 0 → 95.3. InputFile 0 → 100. InputWithText 0 → 97.2. InputWithButton held 0 with a 256px group against React’s 768px. The width fix awaits capture. |
| Separator | SeparatorDemo 0 → 100 |
| Slider | SliderDemo 0 → 99.9 |
| Tabs | TabsDemo 0 → 96.2 |

The chart API couples both axes, has no individual tick-margin setting and exposes no bar corner radius. The combobox API places its editor inside the popup and exposes no editable chip input. The avatar API lacks the stacked count and badge parts. ItemSize exposes Default and Sm. InputGroupControl lacks read-only mode for the clipboard demo.

Initial plain and cold suites aborted in `every_documented_demo_is_lifted_at_setup` during provider-free design initialization. GUI-PRESET supplied the shared-init fix. An intermediate build stopped at `value/source.rs:959`; the compile check subsequently passed with the calendar’s typed callback. The motion engineer updated five targets: accordion “What is your return policy?”, tabs “Analytics”, collapsible “Order #4189”, hover-card “Hover Here” and navigation-menu “Getting started”. The hover-card waits still cover its 10ms open and 100ms close delays.

The historical audit now requires each class-b row to appear in the active queue or carry a migrated status. The six mapping tests pass. Removing Accordion’s migrated status in memory reproduced the intended failure. The pinned framework examples are in the sparse checkout, and all 11 UI imports resolve to the Radix base. The TanStack Profile Settings card rendered at 448 × 317 in Vega and 448 × 284 in Nova.

The next Vega run captured 54 demos across nine pages. Eighteen completed fixtures left the queue.

| Fixture | Before | Captured |
| --- | ---: | ---: |
| BubbleVariantsDemo | 0 | 22.1 |
| CalendarDateAndTimePicker | 0 | 96 |
| CalendarDateBirth | 0 | 100 |
| DatePickerDemo | 0 | 100 |
| CalendarNaturalLanguagePicker | 0 | 97.3 |
| EmptyDemo | 98.3 | 100 |
| EmptyOutlineDemo | 99 | 100 |
| EmptyAvatarDemo | 86.7 | 100 |
| EmptyAvatarGroupDemo | 73.2 | 100 |
| ItemDropdownDemo | 37.3 | 100 |
| ItemVariantDemo | 0 | 99.8 |
| MenubarDemo | 0 | 100 |
| MessageDemo | 96.1 | 99.6 |
| MessageAvatarDemo | 98.2 | 100 |
| MessageActionsDemo | 71.9 | 97.4 |
| MessageGroupDemo | 99.3 | 100 |
| SpinnerDemo | 0 | 98.6 |
| SpinnerBadgeDemo | 58.2 | 100 |
| SpinnerButtonDemo | 65.9 | 100 |

ItemDropdown retains a queue entry for the extra-small items in its open menu. BubbleTooltip fell from 76.8 to 76.7. Its button reaction reserves 32px in the component, and the capture is 384 × 122 against React’s 384 × 116. A guard issue records this for STY-MAIA. The dropdown calendar captions measure 310px against React’s 250px. ItemGroup measured 278px against 384px. The fixture now stretches its group up to that cap.

All 28 Formisch, TanStack Form and React Hook Form examples mounted in Vega with a visible Radix card. The source scanner now includes the pinned form directory. The React select card measured 512px in Vega and Nova after enabling its `sm:max-w-lg` utility. The standard shooter captured TanStackFormInput in each preset at 2560 × 1800. The card measured 448 × 317 in Vega and 448 × 284 in Nova. All 28 native framework mappings now select these React examples. The six mapping tests passed with the final mapping. The plain accordion motion filter passed all ten selected tests.

The full docs suite passed with 57 tests and one ignored, plain and cold. The filtered motion walks passed 10/10 in each mode. Additional scenario targets changed with the fixtures: chat.tsx in the code block tabs, Next.js in the combobox, layout.tsx in the file tree, sk-... in the input, Verify in the OTP form, monserrat44@example.com and ken99@example.com in the table, and Edited app/login/page.tsx in the trace sheet. The accordion walk also uses How can I contact customer support?.

The spinning LoaderCircle restored SubagentRunningDemo and TraceStatusDemo to 100 in both Vega and Lyra. SubagentRunning measured 370 × 73 in Vega and 320 × 62 in Lyra on both sides. TraceStatus measured 170 × 100 on both sides in Vega. Lyra measured 148 × 86 native and 148 × 85 React. TraceDescriptionDemo rose 90.4 → 100 and TraceCommitDemo 76 → 87.8. The concurrent Vega survey had already raised those two floors, and the targeted capture reproduced both values.

The 100-demo Vega batch retired 27 rows. ChartBarDemoAxis retains its queue entry for the public chart parts.

| Page | Vega scores from the starting floors |
| --- | --- |
| button-group | ButtonGroupSizeDemo 97.5 → 100. ButtonGroupNestedDemo 0 → 91.9. ButtonGroupWithDropdownMenuDemo 96.6 → 99.6. ButtonGroupWithSelectDemo 57.1 → 74.1. |
| carousel | CarouselApi 0 → 100. CarouselSize 0 → 100. CarouselOrientation 0 → 100. |
| chart | ChartBarDemoAxis 5.1 → 5.2. |
| checkbox | CheckboxDemo 0 → 99.7. CheckboxDisabled 0 → 100. |
| form | InputForm 0 → 96.7. |
| hover-card | HoverCardDemo 0 → 100. |
| input | InputWithButton 0 → 96.5. |
| input-group | InputGroupDemo 0 → 96.3. InputGroupWithTooltip 0 → 98. InputGroupWithSpinner 84.7 → 94.7. InputGroupWithTextarea 98.1 → 100. |
| input-otp | InputOTPDemo 0 → 100. InputOTPPatternDemo 0 → 100. |
| pagination | PaginationDemo 33.8 → 100. |
| scroll-fade | ScrollFadeRTLDemo 0 → 100. |
| shimmer | ShimmerDemo 16.8 → 100. |
| sidebar | SidebarDemo 4.6 → 94.5. |
| toggle | ToggleDemo 0 → 100. ToggleOutlineDemo 0 → 100. ToggleDisabledDemo 0 → 100. |
| toggle-group | ToggleGroupDemo 0 → 100. ToggleGroupDisabledDemo 0 → 100. |

InputWithButton uses a width on the page's public group. CarouselPlugin measured 74.9 against a concurrent 100 floor. The next isolated run checks its auto-rotation state. The data table now uses the React extra-small row action, and the navigation page contains the three React top-level entries. Its outside-click walk reopens Getting started.

The 105-demo Vega batch retired 54 rows.

| Page | Vega scores from the starting floors |
| --- | --- |
| chat | CheckpointDemo 0 → 100. |
| code-block | CodeBlockHeaderDemo 92.2 → 96. CodeBlockBasicDemo 60.1 → 98.7. CodeBlockLineNumbersDemo 99.2 → 99.6. CodeBlockDiffDemo 90.9 → 99.9. CodeBlockFloatingActionsDemo 92.6 → 98.9. CodeBlockDestructiveDemo 0 → 100. CodeBlockSizeDemo 93.9 → 97.3. CodeBlockHighlightedLinesDemo 90.4 → 100. CodeBlockStartLineDemo 77.1 → 100. CodeBlockDemo 96 → 99.1. CodeBlockActionsDemo 69.6 → 97.8. CodeBlockLanguagesDemo 93.6 → 100. CodeBlockChatDemo 76.8 → 100. CodeBlockShowMoreDemo 45.4 → 99.8. CodeBlockShowMoreScrollDemo 45.4 → 99.8. CodeBlockTabsDemo 81.2 → 97.9. CodeBlockRTLDemo 91.5 → 96.9. CodeBlockTypesetDemo 70.7 → 97.4. CodeBlockStreamingDemo 0 → 99.9. |
| collapsible | CollapsibleDemo 43.4 → 100. |
| command | CommandDemo 0 → 98. |
| field | FieldInputDemo 0 → 98.3. FieldFieldsetDemo 0 → 97.6. FieldGroupDemo 0 → 96.2. FieldChoiceCardDemo 0 → 99.8. FieldCheckboxDemo 0 → 99.7. FieldRadioDemo 0 → 100. FieldSwitchDemo 0 → 100. FieldTextareaDemo 0 → 99.6. FieldSliderDemo 0 → 99.9. FieldSelectDemo 0 → 100. FieldResponsiveDemo 0 → 98.8. |
| file-tree | FileTreeDemo 92.3 → 100. |
| kbd | KbdWithButton 0 → 94.8. KbdWithTooltip 60.3 → 100. |
| message-scroller | MessageScrollerAnchoringDemo 96.2 → 99.4. MessageScrollerCommandsDemo 66.5 → 75.5. MessageScrollerLoadHistoryDemo 76 → 79.8. MessageScrollerOpeningPositionDemo 64 → 64.7. MessageScrollerScrollableDemo 66.3 → 88. MessageScrollerVisibilityDemo 44.4 → 93.7. MessageScrollerGroupChatDemo 83.8 → 94.7. |
| native-select | NativeSelectDisabledDemo 0 → 100. |
| plan | TaskDemo 42.5 → 100. |
| radio-group | RadioGroupDemo 47.2 → 100. |
| resizable | ResizableDemo 0 → 99.3. |
| select | SelectDemo 40.7 → 100. SelectScrollable 0 → 100. |
| stack-trace | StackTraceFramesDemo 83.4 → 100. |
| terminal | TerminalDemo 77 → 99.9. TerminalErrorDemo 77.9 → 95.4. |
| textarea | TextareaDisabled 0 → 91.5. |
| typography | TypographyInlineCode 0 → 100. |

MessageScrollerPreviousContext measures 63.8 against 69.5, with both sides at 385 × 591. CodeBlockAnsi, outside the authored queue, measured 97.6 against 97.7.

The 28 framework forms matched React's ink width and height in Vega. Across Formisch, TanStack and React Hook Form, Bug Report rose 2.6 → 96.5, Input 41.6 → 99.6, Textarea 45.1 → 99.9, Select 47.1 → 100, Switch 43.4 → 100, Checkbox 20.8 → 97.2 and Complex 0 → 99.9. All three radio cards held 99.9. Array held 98.2 for Formisch and React Hook Form and 98.9 for TanStack. The React Hook Form password card rose 51.4 → 99.5.

The 22-demo public-parts run captured AvatarDemo 0 → 98.8 (264 × 32 on both sides), InputGroupWithButton 95.5 → 96.8 (384 × 156 on both), ItemGroupDemo 0 → 100 and ItemSizeDemo 0 → 100 (448 × 244 on both). ItemDropdown uses the new XS part and a 26px avatar. Its trigger held its raised floor of 100. Its remaining open-menu difference is the email’s leading-none override; Maia owns the ItemDescription decorator gap.

## Verification after the public component updates

The mapping suite passed 6/6 and the live Chrome capture suite passed 4/4. The verdict runner installs with `npm ci`. The lockfile selects Formisch 0.4.6, TanStack Form 1.33.6, React Hook Form 7.92.0 and Hook Form Resolvers 3.10.0. Before and after the form dependency and Tailwind source changes, the Vega radix AlertDemo and AlertDestructive scored 100 and measured 448 × 192 and 448 × 88 respectively.

The eight SVGs in `pages/icons/` match the official Tabler Icons v3.55.0 release tag byte for byte. They are `bell.svg`, `brand-javascript.svg`, `cloud.svg`, `corner-down-left.svg`, `folder-code.svg`, `git-branch.svg`, `refresh.svg` and `star.svg`. The MIT text and version are in `LICENSE-tabler.txt`.

Vega retired CodeBlockMarkdown (0 → 99.9), ContextMenu (0 → 100), MessagePattern (0 → 96), NavigationMenu (0 → 100), EmptyBackground (0 → 100) and ItemDropdown (37.3 → 100). ItemDropdown now uses the public description decorator for the open menu email’s tight leading. CodeBlockAnsi measured 97.7 → 97.6 from the fractional page origin covered by the verdict issue. Its floor stays at 97.7.

DataTable uses automatic tracks for all five columns. The public table computes widths independently in each row. The header columns measure 125/159/197/169/117 px and the first data row 104/152/239/150/120 px. Chrome shares 43/159/362/130/71 px across all rows. Both tables measure 768 × 347. The Vega floor rose 0 → 57.6. The queue retains the STY-API issue. The OTP card uses its intrinsic width with a 448 px maximum. It measures 450 × 349 against React’s 370 × 349. STY-API has the measurement.

| Style | BubbleReactions | BubblePopover | BubbleTooltip | Scroller opening position | Scroller previous context |
| --- | --- | --- | --- | --- | --- |
| Vega | 76.2 → 99.1 | 77 → 100 | 76.8 → 100 | 64.7 → 64.7 | 69.5 → 63.8 |
| Nova | 99.1 → 99.1 | 100 → 100 | 100 → 100 | 66.3 → 66.3 | 70.4 → 70.4 |
| Maia | 99.2 → 99.2 | 100 → 100 | 100 → 100 | 64.7 → 62.7 | 65.1 → 64.3 |
| Lyra | 73.9 → 99.4 | 74.4 → 100 | 74.2 → 99.6 | 74.8 floor, crop rejected | 84.4 floor, crop rejected |

The two React scrollers pad their content inside the viewport. The native public API exposes the scroll viewport itself for decoration. Both rows remain with STY-API. For Lyra the comparator sampled RGB 230/230/230 just outside the upper-left crop and white at the other three corners. A verdict issue records the rejected references.

Chart and table scenarios passed in both modes, one and three tests respectively. The chart passed the docs example build and Clippy with warnings denied. The four interaction scripts for button group, context menu, OTP and navigation menu completed plain and cold. The independent navigation-menu motion test fails plain and cold at 500 ms, seed 17. Across the previous projection and the UI frame, 8,391 pixels differ in x49–393, y147–290. The engine issue includes the reproducer and the saved image.

KbdWithButton now uses the end slot and the 2 px translation from React. Vega rose 94.8 → 100 and Maia 95 → 100. Restoring the inactive audio icon’s muted foreground brought ButtonGroupInputGroup back from 89.1 to 92 in Vega and 90 to 92.8 in Maia, with its voice action still working. Guard issue 334 is closed.

BubbleVariants retains its queue entry for “markdown leading, STY-API”. Its seven lines of ghost markdown use 20 px body leading inside a 22.75 px bubble text role. At the orchestrator’s direction, the Vega floor moves from 22.1 to the measured 1.8. The fixture leaves the text role to the component.

The native carousel capture holds the mount frame. Its focused test found only slide 1, then observed slide 2 enter after advancing 2.5 seconds. The test passed plain and cold. Chrome froze the mounted example, verified the first card’s label and center, and captured it on two separate launches. The docs suite excluding the separately reproduced navigation motion check passed 60 tests in each mode, with the measurement harness ignored.

## Round 2

InputDemo now pairs the API Key label and password editor with `ControlLabel`. Clicking the label in the 480 × 800 fixture sets the password editor’s focused flag. Round 1 reproduced an unhandled click on the same label.

SidebarDemo binds its minimum height to the tracked logical window height. At 1280 px wide, the wrapper measured 900 px and then 720 px after a resize. ButtonSize uses the same public window signal to bind its flex direction. All four groups stack at 639 px and share a row at 640 px. The previous fixtures used a fixed 900 px height and an unconditional row. All three scenarios passed plain and with `GUI_COLD_CHECK=1`. The docs example passed `cargo check --locked`.

The manifest, npm-generated lockfile and installed packages agree on Formisch 0.4.4, TanStack React Form 1.20.0 and React Hook Form 7.62.0. The previous lock resolved 0.4.6, 1.33.6 and 7.92.0 respectively. A clean `npm ci` succeeded. Fresh React captures on port 5700 met all 28 Vega form floors against the existing release binary (99/100 overall).

The rebuilt release binary confirmed all 28 form floors, ButtonSize at 100 and InputDemo at 99.4. The initial capture reproduced issue 352: SidebarDemo scored 0.0, with a native height of 64 px against React’s 900 px. Both native capture passes now publish the logical React viewport of 1280 × 900 before the page mounts. SidebarDemo measured 275 × 900 on both sides and scored 94.6 against its 94.5 floor. ButtonSize, CarouselSize and NavigationMenuDemo each held 100. Issue 352 is resolved. The autoplay scenario checks the reference viewport at capture and shows the below-fold carousel before advancing the clock. It passed plain and cold. The three requested files passed the edition-2024 rustfmt check.

ItemDropdownDemo now builds each extra-small entry with `MenuEntry::item` and retains the explicit 8 px padding. Its closed trigger held the Vega floor of 100 on port 5700, measuring 86 × 36 on both sides with 0.0% differing pixels. The open-menu test `dropdown_xs_item_content_starts_inside_the_border` passed plain and cold, including the 9 px inset from the border and padding. The docs example passed `cargo check --locked`.
