# STY-LUMA

Implement the Luma preset under stage 2 of [the style brief](styles-brief.md). Read the Luma column in the residual registry and the pinned React sheet at `references/shadcn-ui/apps/v4/registry/styles/style-luma.css`. Use the Vue fallback mapping from D185 where applicable. Check the [style checklist](styles-fields.md) against the sheet.

Start with the Luma preset values. Verify the surface corners and shadows, filled fields, switch thumb geometry, slider thumb and navigation panel spacing against the source rules. D186 governs additions to Design. Record the eight sheet values and the existing roles or scales tested when requesting a new field.

Register Luma in the public presets and docs selector, exercise a mounted preset switch plain and cold, and include it in the design registry test. Run the light verdict across the mapped demos. Record the baseline and floor from a single final report. The target is 99. Recheck the established floors on pages affected by shared component edits and run the coordinated measurement before review. The guard cap is three rounds.

## Round 1 preset

The preset uses the React Radix sheet at `45bbf9ba`. The verdict manifest uses Vue `d1bf1b3a` for the D185 fallbacks. In particular, the Vue number-field input has no shadow.

| Treatment | Luma value | React hook |
| --- | --- | --- |
| Controls and fields | 24/32/36/40 px control heights, 4xl controls, 3xl single-line fields, 2xl textarea, input/50 fill and 3 px focus ring at 30% | `cn-button-size-*`, `cn-input`, `cn-textarea`, `cn-select-trigger` |
| Surfaces | Card 4xl/md, popup 3xl/lg, modal 4xl/xl. These rings use foreground/5 in light and foreground/10 in dark. The sheet and floating drawer use xl shadows. | `cn-card`, `cn-select-content`, `cn-dialog-content`, `cn-sheet-content`, `cn-drawer-content` |
| Switch | Default track 44 × 20 px and thumb 24 × 16 px. Small track 28 × 16 px and thumb 16 × 12 px. The 2 px border leaves 16/8 px of travel, matching the thumb width minus 8 px. | `cn-switch`, `cn-switch-thumb` |
| Slider | 8 px track and a 24 × 16 px horizontal thumb, transposed vertically. The white thumb uses an md shadow. | `cn-slider-track`, `cn-slider-thumb` |
| Navigation | 3xl viewport with an lg shadow, 10 px panel padding and 12 px at the right edge. | `cn-navigation-menu-viewport`, `cn-navigation-menu-content` |

The preset starts from the existing roles and residual dimensions. The checkbox and radio rules both use input/90 with a transparent resting border. The radio keeps an 8 px selected dot in light and grows to 10 px in dark. The existing radio reader hardcodes its off fill and border and uses one diameter across both schemes.

The first full light draft scored 96.325/100 across 389 demos. RadioGroupDemo, SwitchDemo and NavigationMenuDemo each scored 100. SliderDemo scored 80 with native ink 320 × 16 px and Chrome ink 320 × 22 px. Chrome's captured layout box is 8 px tall, and both thumbs are 24 × 16 px. The 2× crop shows Chrome's resting ring at the top of the thumb where the native pixels read as background. The light run gives no evidence for a radio reader change in this round.

D203 adds `parts.slider.thumb_rest_ring`. In registry order, Vega, Nova, Maia, Lyra, Mira and Sera omit it, and Luma and Rhea use a one-pixel black/10 ring. The existing border paints inside the thumb, the interaction ring uses its own width and focus tone, and the md shadow is blurred. The regression scenario failed before the fix with a missing resting ring after confirming the 24 × 16 px thumb. It checks the resting ring, hover and keyboard focus on the same slider.

Issue 456 records the shared CodeBlock surface gap. The pinned Luma and Rhea rules add a muted background and exterior foreground ring where the component currently uses an inset border and a transparent light background. The draft report is retained in `target/shadcn-verdict/luma/draft-before-rest-ring/`.

## Six-preset design shape gate

The decoder checks 229 residual rows plus the style's chip colour role. The shape gate then reports 46 similarities across 32 distinct residual paths. The table follows the registry order Vega, Nova, Maia, Lyra, Mira, Luma, Rhea, Sera. It gives the relevant utilities and their effective values. For full selectors and compound cells, see [the residual registry](../../crates/shadcn/src/design/residual.tsv) and the named hooks in [the pinned React sheets](../../references/shadcn-ui/apps/v4/registry/styles/). NumberField uses the D185 Vue fallback. Numeric geometry is in logical pixels. M denotes weight 500, N 400, S 600, and R relaxed leading.

| Residual path | Pinned utilities, in sheet order | Effective values | Candidate and classification |
| --- | --- | --- | --- |
| `parts.alert.title` | font-medium ×7 / font-semibold text-sm | 14M/14M/14M/12M/12RM/14M/14M/14S | Retain. `text.control.default_size` and `.lg` are 12S uppercase, widest in Sera. Alert inherits body size and leading with a distinct Sera weight. |
| `parts.attachment.insets.xs` | has-media:p-1 ×7 / has-media:p-1.5 | 4/4/4/4/4/4/4/6 | Retain. `spacing.gap.sm` and `.xs` are 4 throughout, including Sera. |
| `parts.badge.text` | text-xs font-medium ×4 / text-[0.625rem] font-medium / text-xs font-medium ×2 / text-[0.625rem] font-semibold uppercase tracking-widest | 12M/12M/12M/12M/10M/12M/12M/10S upper widest | Retain. `text.control.xs` in Sera is 12S uppercase, widest. |
| `parts.card.spacing` | --card-spacing:--spacing(6/4/6/4/4/6/5/8) | 24/16/24/16/16/24/20/32 | Retain. `space.s6` is 24 in Rhea and Sera (dialog p-6); card is 20 and 32. |
| `parts.check.radio_checked` | data-checked:bg-primary + size-2 ×5 / data-checked:bg-primary + size-2 dark:size-2.5 ×2 / data-checked:border-foreground + size-2 | Filled 8/8 ×5 / Filled 8/10 ×2 / Dot 8/8 | Normalize. Current decoder takes first size and stops. The existing enum represents one diameter. Sera changes the treatment, and Luma/Rhea change dark diameter. |
| `parts.code_block.action_inset_small` | top-2 end-2 / top-1.5 end-1.5 / top-2 end-2 / top-1.5 end-1.5 ×2 / top-2 end-2 ×3 | 8/6/8/6/6/8/8/8 | Consolidate to `space.s2`; Rhea and Sera also use 8 here and in the regular s2 ladder. |
| `parts.code_block.title_glyph_small` | size-3.5 override / inherit size-3.5 / size-3.5 override / inherit size-3.5 ×2 / size-3.5 override ×3 | 14 ×8 | Consolidate to a component constant after normalizing inherited size. Explicit and inherited utilities have the same effect in all eight. |
| `parts.combobox.chip_padding_start` | px-1.5/px-1.5/px-2/px-1.5/px-1.5/px-2/px-1.5/px-2 | 6/6/8/6/6/8/6/8 | Retain. `spacing.beside_icon.sm` and `.xs` are 8 in Rhea; Sera sm is 12. |
| `parts.combobox.chips_inset` | with-chip:px-1.5/px-1/px-1.5/px-1/px-1/px-1.5/px-1/px-0 | 6/4/6/4/4/6/4/0 | Retain. `space.s1_5` uses 6 in the regular Rhea and Sera ladder. |
| `parts.command.corner` | rounded-xl! ×2 / rounded-4xl / rounded-none / rounded-xl / rounded-4xl / rounded-3xl / no override | xl/xl/4xl/0/xl/4xl/3xl/0 | Retain. `corners.modal` is capped 4xl at 24 px in Rhea. |
| `parts.command.input_start` | addon:pl-2! ×2 / inherit pl-3 / addon:pl-2! / inherit pl-2 / inherit pl-3 / inherit pl-2 / group px-3 | 8/8/12/8/8/12/8/12 effective starts | Consolidate candidate. Matches `spacing.inset` in all eight. Normalize Sera's padding on the group and inherited padding elsewhere before choosing the component reader. `spacing.beside_icon.lg` is 12/20 in Rhea/Sera. |
| `parts.drawer.shadow` | no override ×5 / before:shadow-xl ×2 / no override | none ×5 / xl/xl/none | Retain. `elevation.modal.shadow` is md in Sera. |
| `parts.input_group.block_x` | px-2.5/px-2.5/px-3/px-2.5/px-2/px-3/px-2.5/no override | 10/10/12/10/8/12/10/0 | Retain. `spacing.control_x.default_size` and `.sm` are 12 in Rhea and 24/16 in Sera. Base InputGroup has no horizontal block padding to inherit in Sera. |
| `parts.input_group.button_xs.height` | h-6 ×4 / h-5 / h-6 ×3 | 24/24/24/24/20/24/24/24 | Retain. `size.xs` is 28 in Sera. |
| `parts.input_group.button_xs.padding_x` | px-1.5 ×4 / px-1 / px-1.5 ×3 | 6/6/6/6/4/6/6/6 | Consolidate candidate. Matches `spacing.gap.default_size` and `.lg` in all eight. The owner should consider the semantic tie between inset and icon gap. |
| `parts.input_group.inline_x` | pl-2/pl-2/pl-3/pl-2/pl-2/pl-3/pl-2/no hook | 8/8/12/8/8/12/8/0 | Retain. `spacing.inset` is 12 in Sera; the Sera hook is commented out and the base supplies no start padding. `spacing.beside_icon.lg` also diverges in Rhea. |
| `parts.item.xs.inset_y` | py-2/py-2/py-2.5/py-2/py-2/py-2.5/py-2/py-2.5 | 8/8/10/8/8/10/8/10 | Retain. `spacing.control_x.xs` is 10/12 in Rhea/Sera. |
| `parts.label.inline` | text-sm leading-none font-medium ×3 / text-xs leading-none / text-xs/relaxed leading-none font-medium / text-sm leading-none font-medium ×2 / peer text-sm font-normal tracking-normal over text-xs font-semibold leading-relaxed uppercase tracking-wide | 14M solid ×3 / 12N solid / 12M solid / 14M solid ×2 / 14N relaxed with normal tracking on peers | Normalize Sera's compound cell to include the pinned peer size and weight. It differs from `text.label` (12S relaxed uppercase, wide). React retains uppercase in this hook; the Vue pin explicitly overrides peer case. |
| `parts.menubar.trigger_text` | text-sm font-medium ×3 / text-xs font-medium / text-xs/relaxed font-medium / text-sm font-medium ×3 | 14M/14M/14M/12M/12RM/14M/14M/14M | Consolidate candidate. `text.control` disagrees in Sera; both trigger readers can derive the upstream value from `text.body` with weight 500 across the eight. |
| `parts.nav.trigger_text` | text-sm font-medium ×3 / text-xs font-medium / text-xs/relaxed font-medium / text-sm font-medium ×3 | 14M/14M/14M/12M/12RM/14M/14M/14M | Same body-role derivation as menubar. Check custom role propagation and existing floors together. |
| `parts.number_field.shadow` | Vue cn-input shadow-xs / no shadow ×7 | xs/none ×7 | Consolidate candidate. Matches `elevation.control` through Sera's shadowless control and separately pinned Vue inputs. |
| `parts.otp.separator_glyph` | size-4 ×7 / size-3.5 | 16 ×7 / 14 | Consolidate candidate. Matches `spacing.glyph.lg` across eight including Sera; the Mira lg button explicitly uses size-4. |
| `parts.popover.corner` | rounded-md/lg/2xl/none/lg/3xl/3xl/none | md/lg/2xl/0/lg/3xl/3xl/0 | Retain. Rhea dropdown popup is 2xl while its popover is 3xl. |
| `parts.questionnaire.shadow` | shadow-xs / no override ×7 | xs/none ×7 | Consolidate candidate. Matches `elevation.control` through the Rhea and Sera control rules. |
| `parts.select.trigger_end` | pr-2/pr-2/px-3/pr-2/px-2/px-3/px-3/px-0 | 8/8/12/8/8/12/12/0 | Retain. `spacing.inset` is 8/12 and `spacing.beside_icon.lg` is 12/20 in Rhea/Sera. |
| `parts.sidebar.row_padding_x` | p-2/p-2/px-3/p-2/p-2/px-3/px-3/px-3 | 8/8/12/8/8/12/12/12 | Retain. `spacing.inset` is 8 in Rhea while `spacing.beside_icon.lg` is 20 in Sera. |
| `parts.switch.unchecked_offset` | size-qualified data-unchecked:translate-x-0 ×5 / data-unchecked:translate-x-0 ×2 / data-unchecked:translate-x-0.25 | 0 ×7 / 1 | Normalize shared-cell comparison. Six built values are zero through two selector forms, and the unbuilt Sera value requires the residual. |
| `parts.toggle.joined_padding` | joined:px-2/px-2/px-3/px-2/px-2/px-3/px-2/px-6 | 8/8/12/8/8/12/8/24 | Retain. `spacing.inset` is 12 in Sera and `spacing.beside_icon.lg` is 12 in Rhea. |
| `parts.toggle.padding.default_size` | px-2.5/px-2.5/px-3/px-2.5/px-2/px-3/px-2.5/px-6 | 10/10/12/10/8/12/10/24 | Retain. Rhea `spacing.control_x.default_size` and `.sm` are both 12. |
| `parts.toggle.padding.lg` | px-2.5/px-2.5/px-4/px-2.5/px-2.5/px-4/px-2.5/px-8 | 10/10/16/10/10/16/10/32 | Retain. Rhea `spacing.control_x.lg` is 16. |
| `parts.toggle.padding.sm` | px-2.5/px-2.5/px-3/px-2.5/px-2/px-3/px-2.5/px-4 | 10/10/12/10/8/12/10/16 | Retain. Rhea `spacing.control_x.sm` and `.default_size` are both 12. |
| `parts.trace.body_top` | mt-2/mt-2/mt-2.5/mt-2/mt-1.5/mt-2.5/mt-2/mt-3 | 8/8/10/8/6/10/8/12 | Retain. `spacing.beside_icon.default_size` is 10/16 in Rhea/Sera. |

The six-preset gate failed at the end of round 1. The findings covered shape consolidation, normalization of compound cells, and individually verified Rhea or Sera differences.

Issues 463 and 464 assign the nine consolidation candidates, three normalization paths and 20 retained differences to the STY-SHAPE follow-up.

## Final light verdict

The final report scored **96.3766/100** across 389 demos (351 React, 38 mapped Vue). It contains 354 PASS, 21 WARN, two BETTER and 12 FAIL results. The scorer exited 1 and 77 demos scored below 99. SliderDemo rose from 80.0 to 100.0, with 320 × 22 px painted bounds on both sides. All other demo scores matched the draft.

The 389 baseline rows and the rounded floor of 96 come from `target/shadcn-verdict/luma/all/verdict.json`, SHA-256 `d00a3009900434f136f9eb04d2e48e7a16d5b68f6b73923093f20bbb29cf5829`. The full manifest and per-demo baseline comparison both passed. The capture checked the Vite root, both reference pins, exact demo manifest, theme and clock. It reused fetched sources and left the pinned checkouts in place.

Across the 120 scoped comparisons on `field`, `slider` and `message-scroller`, Nova, Maia, Lyra and Mira met every floor. Vega met 23 of 24. Its PreviousContext demo scored 64.4 against 69.5 on both the pre-fix and final native binaries with identical Chrome references and byte-identical native PNGs. Issue 464 records that existing variance.

The mounted preset switch, horizontal and vertical slider geometry, slider rest/hover/keyboard focus, and small switch geometry and no-remount scenarios passed plain and with `GUI_COLD_CHECK=1`. The canonical scoreboard command stopped before starting its harnesses because the six-preset shape gate failed.

The authorized direct call to the scoreboard's existing measure function exited 0 in round 1. It appended 342 counters across 75 cases, with zero failed harnesses, zero gated regressions and no warnings. No setup, unmount, binding or layout counter increased. The canonical scoreboard had exited 1 at the shape gate.

## Round 2 unchecked radio

D204 uses the shared check-control treatment for unchecked radio fill. The pinned `cn-radio-group-item` and `cn-checkbox` hooks pair `border-input dark:bg-input/30` in Vega, Nova, Maia, Lyra and Mira, `bg-input/90 border-transparent` in Luma and Rhea, and `border-input bg-transparent` in Sera. A declared light `Ink::Clear` keeps the input-colored resting border in both schemes. The background uses the active scheme's fill. The checked and focus-visible branches remain explicit.

The mounted regression failed on the pre-fix library at its Luma light assertion. The mounted radio resolved to a clear fill and input border instead of input/90 and a clear border. The scenario switches through all six built presets in light and dark and checks the same node identity and the resolved paint.

The test passed plain and with `GUI_COLD_CHECK=1`. All 41 Luma demos on the radio, field, and three form pages matched their round 1 scores. The 205 established-style comparisons found three scores 0.1 below their historical floors. The original optimized pre-D204 executable had been replaced by Cargo, so the pre-fix comparison relinked the docs against the retained pre-D204 debug library. The post-fix comparison used the retained optimized executable built after D204. Both used the same pinned Chrome PNG and crop rectangle for each row. Their native PNGs match byte for byte and their verdict rows are identical.

| Style and demo | Historical floor | Pre-D204 | Post-D204 | Native PNG SHA-256 prefix |
| --- | ---: | ---: | ---: | --- |
| Nova TanStackFormArray | 98.8 | 98.7 | 98.7 | `e2cbd02ef32c` |
| Maia FormischComplex | 100.0 | 99.9 | 99.9 | `c0db81af0894` |
| Maia VeeValidateComplexDemo | 100.0 | 99.9 | 99.9 | `c0db81af0894` |

The matching native frames reproduce the floor misses before the change. Paired reports and the captured specimens are under `target/shadcn-verdict/{nova,maia}/sty-luma-radio{,-before-D204}/`.

## Round 2 disabled field labels

The pinned InputDisabled and TextareaDisabled demos mark both the field and the control disabled. The native gallery now disables the two existing labels so their built-in disabled treatment dims Email and Message. Luma InputDisabled rose from 90.6 to 99.6 and TextareaDisabled rose from 81.2 to 99.7. The 48 light comparisons across the two affected pages and the six presets all met their historical floors.

## Round 2 multiple combobox

All eight pinned `cn-combobox-chips` rules specify `bg-clip-padding`. The mounted Luma regression checks the 320 × 36 px layout box, a pointer hit on its left border, pixels along the four transparent border edges and the fill immediately inside. It failed before the fix at the first border pixel, which was field gray. The multiple trigger now uses the padding-box background clip. All five inline combobox scenarios passed plain and with the cold checker enabled.

The same-reference comparison kept every old-style ComboboxMultipleDemo at 100.0. Luma rose from 90.0 to 100.0 as native ink shrank from 320 × 36 to Chrome's 318 × 34 px. All 30 combobox scores met their existing floors. The paired captures and reports are under `target/shadcn-verdict/<style>/sty-luma-combobox{,-before}/`.

## Round 2 full verdict

The full light verdict scored **96.4730/100** over 389 demos, with 355 PASS, 20 WARN, two BETTER and 12 FAIL. The scorer exited 1 and 74 demos scored below 99. ComboboxMultiple, InputDisabled and TextareaDisabled were the only changed scores. The rounded floor stays at 96. The baseline rows match the full round 2 report in `target/shadcn-verdict/luma/round2/verdict.json`, SHA-256 `3b3924936215762a35a906e1ed92ec1b5cfffb9a45ef307109a69348bb51ea16`. The round 1 report remains in `target/shadcn-verdict/luma/all/`.

The radio-group, input and textarea gallery scripts each ran plain and with `GUI_COLD_CHECK=1`, producing 28 frames in each mode. The round 2 gallery executable is retained beside its report. The first round's original optimized executable was overwritten by Cargo. Both full reports and the scoped before-and-after captures remain available.

## Round 2 integrated measurement

The single canonical `python3 tools/score.py --measure` exited **0** on the shared tree at HEAD `3197f43ef18810f3b935433c1bd2eeef6aaff376` with SHAPE-6 applied. The shape gate passed and the scoreboard found 478 design leaves, 220 residuals, and zero unread fields. The 08:57 ledger append contains 342 counters from 75 cases with zero gated regressions or failed commands. No setup, unmount, binding or layout counter increased.

| Case | Counter | Previous | Round 2 |
| --- | --- | ---: | ---: |
| Slice options mount, 1,000 | Instructions | 491,612,000 | 513,415,000 |
| Slice tab change without kept tabs, 5 | Allocations | 346 | 352 |
| Slice tab change without kept tabs, 5 | Bytes | 133,339 | 133,644 |
| Slice tab change without kept tabs, 5 | Instructions | 1,653,430 | 1,680,080 |
| Docs sort | Allocations | 14,664 | 14,666 |
| Docs filter | Allocations | 29,888 | 29,899 |

The source input digest was `c50ca4b8a75ab3b5fa30e5e9c62e9c00c37a4c9a31f79d3e1f5901ab53708927` at launch and `cebb168614d817714ac08f19660da8d53b92501cdc16a6dc6c222c5897efd772` at completion. The shared checkout changed during the run. The scoreboard also reported an increase in workspace engine debt from its previous recorded row.

`tools/check.sh` exited 1 on the shared checkout. Its motion scenarios, compile-fail doctests, design shape, and scoreboard ratchets passed. It reported a SHAPE-6 API snapshot mismatch during concurrent edits, GUI formatting differences, ChatCN Clippy failures, a SHAPE-6 test-only delimiter lint subsequently corrected by its owner, and unavailable offline dependencies. Formatting and diff checks passed on the Luma-owned changes.

## Round 3 Command groups and Sidebar portrait

The eight pinned `cn-command-group` cells resolve to 4/4/4/0/4/6/4/6 px in registry order, matching the menu panel inset. The mounted regression measured 4 px on both edges of a Luma group heading before the change. Command group rows now read `menu_panel_padding()`. The mount keeps the heading ID while its inset follows Vega, Luma and Lyra. All seven Command tests passed plain and with `GUI_COLD_CHECK=1`. The Command and Sidebar gallery scripts rendered 46 frames in each mode.

The React Sidebar fixture uses the local `/avatars/shadcn.jpg` from pin `45bbf9ba`. The fetch script converts it to the gallery's existing PNG cache using the pinned file bytes. Running just that block created a valid 400 × 400 PNG from an empty entry. The Luma gallery inspector confirmed the image occupies the same 32 × 32 px slot as the `CN` fallback when the cache is absent.

All 12 scoped comparisons met the committed floors and the same-reference round-2 control. Five established Command crops are byte-identical. Mira's Sidebar grade remains FAIL while its score rises above the established floor. The paired reports are in `target/shadcn-verdict/<style>/sty-luma-round3{,-control}/`, with Luma's control in `target/shadcn-verdict/luma/round3-control/`.

| Style | Command round 2 → round 3 | Sidebar round 2 → round 3 |
| --- | ---: | ---: |
| Vega | 98.0 → 98.0 | 94.6 → 98.9 |
| Nova | 98.0 → 98.0 | 94.6 → 98.9 |
| Maia | 98.1 → 98.1 | 94.0 → 98.3 |
| Lyra | 97.9 → 97.9 | 93.7 → 98.2 |
| Mira | 97.8 → 97.8 | 63.4 → 67.2 |
| Luma | 89.3 → 98.9 | 90.5 → 94.8 |

## Round 3 final light verdict

The 389-demo Luma report scores **96.5087/100**, up from 96.4730. The native scorer exited 1 with 356 PASS, 19 WARN, two BETTER and 12 FAIL. The 99 target remains open. Only Command and Sidebar changed. The round-2 executable from checkpoint `aa4ee394` reproduced the round-2 JSON byte for byte on the same 389 Chrome PNGs and crop rectangles. The other 387 native crops are also byte-identical between the control and candidate.

The final report is `target/shadcn-verdict/luma/round3/verdict.json`, SHA-256 `11056b85c002f50976220fe4cda98e5db686e0a814d086a57b149af5f32635f4`. Both pinned checkouts, Vite root on port 5750, manifest, clock, theme, and capture count were verified. The candidate gallery SHA-256 is `abef82c17e97239b27346f2f2a770988658c6d9092a004ecf38a4d785b056ad4`. The full baseline and same-reference comparisons both exited 0. All 389 rows in `baseline/luma.tsv` match this report, and the rounded floor rose from 96 to 97.

## Below 99 at the round cap

Every row below 99 in the final report is listed here. The observations come from the paired crops and difference masks in the final report directory. For the CodeBlock page, the native inset border and transparent light fill differ from the pinned muted fill and exterior ring in #456. Its rows also record the local ink differences. Issue numbers identify follow-up rows in [the issue ledger](../issues.tsv).

| Demo | Score | Observed difference | Issue |
| --- | ---: | --- | --- |
| `AttachmentTriggerDemo` | 98.5 | File and preview glyph pixels differ inside equal trigger bounds. | #391 |
| `AvatarDemo` | 98.8 | The +3 group count is darker than the reference. | #468 |
| `ButtonGroupNestedDemo` | 98.6 | The message placeholder's ink shifts inside the joined field. | #392 |
| `ButtonGroupInputGroupDemo` | 98.6 | The message placeholder's ink shifts inside the input group. | #392 |
| `CalendarDemo` | 98.6 | Selected-day paint differs while the calendar bounds match. | #388 |
| `CalendarPersianDemo` | 72.3 | Caption and Persian day numeral pixels differ at equal bounds. | #388 |
| `CalendarDateAndTimePicker` | 95.3 | Date chevrons and time text differ. Native ink is 1 px wider. | #388 |
| `ChartDemo` | 0.0 | Interactive card is 622 px wide against 770 px. Bar positions, heights and header labels differ. | #389, #362 |
| `ChartBarDemo` | 0.0 | Native is 748 × 426 against 732 × 402. Bar spacing and heights differ. | #389, #362 |
| `ChartBarDemoAxis` | 47.4 | Bar tops and category positions disagree. Native is 6 px taller. | #389, #362 |
| `ChartBarDemoLegend` | 64.3 | Bar tops and category positions disagree above the legend. Native is 4 px shorter. | #389, #362 |
| `ChartBarDemoTooltip` | 67.9 | Bar tops and category positions disagree. Native is 2 px taller. | #389, #362 |
| `CodeBlockHeaderDemo` | 90.7 | Title, action and code ink differ within matching heights. | #456 |
| `CodeBlockBasicDemo` | 91.3 | Code lines and surface treatment differ within matching heights. | #456 |
| `CodeBlockLineNumbersDemo` | 93.0 | The line-number gutter and code ink differ. | #456 |
| `CodeBlockDiffDemo` | 90.8 | Tinted diff lines and title ink differ. | #456 |
| `CodeBlockFloatingActionsDemo` | 90.6 | Floating action glyphs and code ink differ. | #456 |
| `CodeBlockDestructiveDemo` | 90.0 | Destructive treatment and code ink differ. | #456 |
| `CodeBlockSizeDemo` | 84.8 | The two size specimens show different code and title positions. | #456 |
| `CodeBlockWrapDemo` | 84.1 | Wrapped code line positions differ. | #456, #314 |
| `CodeBlockHighlightedLinesDemo` | 92.4 | Highlighted code rows and their contents differ. | #456 |
| `CodeBlockStartLineDemo` | 90.9 | Offset line numbers and code ink differ. | #456 |
| `CodeBlockDemo` | 90.9 | Header actions and code ink differ at equal heights. | #456 |
| `CodeBlockActionsDemo` | 89.5 | Action glyphs and code ink differ. | #456 |
| `CodeBlockAnsiDemo` | 91.8 | ANSI-colored code and its surface differ. | #456 |
| `CodeBlockHeightDemo` | 89.2 | The clipped code window and action ink differ. | #456 |
| `CodeBlockHighlightingDemo` | 92.1 | Syntax token ink and title pixels differ. | #456 |
| `CodeBlockLanguagesDemo` | 76.8 | Title and token rows shift through the language examples. Native is 4 px taller. | #456 |
| `CodeBlockChatDemo` | 85.8 | Code output and following chat text differ. Native is 2 px taller. | #456 |
| `CodeBlockShowMoreDemo` | 90.9 | Code ink and the Show more affordance differ. | #456 |
| `CodeBlockShowMoreScrollDemo` | 90.9 | Code ink and the scroll reveal affordance differ. | #456 |
| `CodeBlockTabsDemo` | 90.6 | Tab labels and code ink differ. Native is 1 px taller. | #456 |
| `CodeBlockTraceDemo` | 86.4 | The code line wrapping differs. Native is 2 px taller. | #456, #314 |
| `CodeBlockRTLDemo` | 95.2 | The RTL title and code pixels differ. | #456 |
| `CodeBlockTypesetDemo` | 89.6 | Wrapped source and frame paint differ. Native is 1 px taller. | #456 |
| `CodeBlockStreamingDemo` | 48.0 | Streaming code wraps differently across output sections. Native is 9 px taller. | #456, #314 |
| `CodeBlockMarkdownDemo` | 83.3 | Token runs and the answer around the markdown output differ. Native is 2 px taller. | #456 |
| `ComboboxDemo` | 98.6 | The framework placeholder text shifts inside equal trigger bounds. | #392 |
| `ComboboxTimezoneDemo` | 89.7 | Both label baselines and the trailing chevron differ inside equal 200 × 48 px bounds. | #469 |
| `CommandDemo` | 98.9 | Group text aligns after the inset fix. Search and item icon outlines still differ. | #393, #312 |
| `FieldGroupDemo` | 96.3 | The Push notifications label differs inside equal field-group bounds. | #395 |
| `NativeSelectFormDemo` | 77.5 | Country label, select and submit sit at different vertical positions. Native is 2 px shorter. | #396 |
| `FormischCheckbox` | 97.8 | The Push notifications checkbox label differs inside equal form bounds. | #395 |
| `StepperForm` | 46.9 | Input rows and the Next action drift relative to aligned step headers. Native is 11 px shorter. | #396 |
| `TanStackFormCheckbox` | 97.8 | The same Push notifications label differs in the TanStack adapter. | #395 |
| `VeeValidateCheckboxDemo` | 97.8 | The same Push notifications label differs in the VeeValidate adapter. | #395 |
| `InputOTPFormDemo` | 0.0 | Native card is 450 px wide against 370 px. Card inset and Verify row positions diverge. | #397, #311 |
| `KbdGroupDemo` | 92.2 | Inline prose moves vertically around aligned keycaps. | #394 |
| `MarkerLinkButtonDemo` | 98.8 | Link icon strokes differ. Native ink is 1 px taller. | #391, #312 |
| `MessageActionsDemo` | 97.6 | Action icons and footer status pixels differ. Native ink is 1 px taller. | #399 |
| `MessagePatternDemo` | 86.6 | Inline actions, code box and the response below it differ. Native is 2 px taller. | #399, #456 |
| `MessageScrollerPreviousContextDemo` | 77.4 | Visible prior transcript lines occupy different vertical positions at equal viewport size. | #400 |
| `MessageScrollerCommandsDemo` | 77.1 | The command transcript lines and message offsets differ at equal viewport size. | #400 |
| `MessageScrollerLoadHistoryDemo` | 80.8 | The older transcript lines sit at different offsets above Load older. | #400 |
| `MessageScrollerOpeningPositionDemo` | 64.2 | The visible transcript and jump controls differ at equal viewport size. | #400 |
| `MessageScrollerScrollableDemo` | 88.3 | The scrollable transcript lines sit at different offsets at equal viewport size. | #400 |
| `MessageScrollerVisibilityDemo` | 94.2 | Visibility labels and visible transcript lines differ at equal viewport size. | #400 |
| `MessageScrollerGroupChatDemo` | 95.9 | Chat bubbles and end-of-viewport transcript lines sit at different offsets. | #400 |
| `NumberFieldDisabledDemo` | 96.4 | The centered disabled number differs. Native ink is 1 px shorter. | #401 |
| `NumberFieldCurrencyDemo` | 98.3 | The currency run differs inside equal field bounds. | #401 |
| `QuestionnaireCardDemo` | 96.8 | The description wraps “handled” onto a different line at equal card width. | #402 |
| `SidebarDemo` | 94.8 | Subnavigation text, tile and portrait corners, and a few glyph strokes still differ. | #403 |
| `SpinnerDemo` | 98.6 | Spinner and payment status ink differ in a row that is 1 px taller natively. | #394 |
| `DataTableDemo` | 74.1 | Header and body columns shift horizontally at equal table bounds. | #404, #290 |
| `TableDemo` | 88.5 | The Method column moves horizontally at equal table bounds. | #404, #290 |
| `TabsDemo` | 96.8 | Inactive labels differ while the active tab and panel align. | #405 |
| `TerminalDemo` | 0.0 | Output wrapping and surface paint differ. Native is 20 px taller. | #390, #314, #456 |
| `TerminalErrorDemo` | 95.9 | Error code output and its border differ, with bounds within 1 px. | #390, #456 |
| `TestResultsDemo` | 86.6 | Failure output wraps differently and shifts the text below it. Native is 2 px taller. | #390, #314 |
| `ToolDemo` | 87.6 | The expanded CodeBlock output has an inset border and a shifted code line. The answer and Replay action move down. | #456, #390 |
| `TraceOpenDemo` | 90.3 | The open output block, command status line and lower action differ. Native is 2 px taller. | #406, #456 |
| `TraceStaticDemo` | 98.4 | The branch glyph differs within equal bounds. | #406, #312 |
| `TraceCommitDemo` | 87.8 | The last added-file row differs from the filename through its line-count marks. | #406 |
| `TraceDemo` | 0.0 | The expanded trace output and text below it shift. Native is 22 px taller. | #406, #314, #456 |

## Round 3 integrated measurement

The single canonical `python3 tools/score.py --measure` exited 0. It ran 75 cases, appended 342 counters at 09:26, and reported zero gated regressions or failed commands. The design gate passed with 478 leaves, 220 residuals and zero unread fields. Setup, unmount, binding and layout counters had zero increases compared with round 2.

The scoreboard started at `aa4ee39439c87dcf69d2fabfeb4be60f45644e41` with 42 tracked files dirty and finished after the shared HEAD advanced to `9e378e2f94ad5f2a8c0d931d2045672ac5dc7d37`. The workspace input digest changed from `71d0342c76251b48ea9c62cb7db7b7bf7867e1c10e43dc3356989b12798df185` to `253b5a517d22c5fc590779be59ce58873cb5bba5c4e014df072176e5d2d7d55f`. These counts describe the integrated workspace. The scoreboard also reported an increase in engine debt against its last saved row.

| Case | Counter | Round 2 | Round 3 |
| --- | --- | ---: | ---: |
| docs/dialog | Allocations | 3,763 | 3,754 |
| docs/filter | Allocations | 29,899 | 29,900 |
| docs/navigate | Allocations | 15,218 | 15,220 |
| slice/options mount n=1000 | Instructions | 513,415,000 | 525,024,000 |
| slice/options mount n=10000 | Instructions | 4,934,440,000 | 5,009,050,000 |
| slice/select close n=10 | Instructions | 2,329,830 | 2,328,290 |
| slice/select close n=1000 | Instructions | 155,502,000 | 160,053,000 |
| slice/select open n=1000 | Allocations | 31,780 | 31,781 |
| slice/select open n=1000 | Bytes | 25,322,900 | 25,323,000 |
| slice/select open n=1000 | Instructions | 207,858,000 | 211,654,000 |
| slice/tab change kept n=500 | Allocations | 1,294 | 1,304 |
| slice/tab change kept n=500 | Bytes | 830,040 | 830,929 |
| slice/tab change kept n=500 | Instructions | 18,659,900 | 19,168,700 |
| slice/tab change not kept n=5 | Allocations | 352 | 346 |
| slice/tab change not kept n=5 | Bytes | 133,644 | 133,339 |
| slice/tab change not kept n=5 | Instructions | 1,680,080 | 1,621,090 |
| slice/tab change not kept n=500 | Instructions | 24,727,100 | 25,109,100 |

The default `tools/check.sh` run exited 1 on the shared checkout. The locked all-targets build, motion scenarios, API snapshot, typed-part doctests, shadcn Clippy, dependency bans, Design shape and scoreboard ratchets passed. Formatting and Clippy failed in shared GUI and ChatCN files. The complete log is `target/shadcn-verdict/luma/round3/check.log`.
