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

Issue 457 records the shared CodeBlock surface gap. The pinned Luma and Rhea rules add a muted background and exterior foreground ring where the component currently uses an inset border and a transparent light background. The draft report is retained in `target/shadcn-verdict/luma/draft-before-rest-ring/`.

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

Across the 120 scoped comparisons on `field`, `slider` and `message-scroller`, Nova, Maia, Lyra and Mira met every floor. Vega met 23 of 24. Its PreviousContext demo scored 64.4 against 69.5 on both the pre-fix and final native binaries with identical Chrome references and byte-identical native PNGs. Issue 465 records that existing variance.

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
