# Stage 2 style checklist

D185 uses React at `45bbf9ba` and Vue at `d1bf1b3` for the mapped fallbacks. Sizes below are logical pixels in xs/sm/default/lg order. The detailed per-role comparison is in [style research §3.8](../research-2026-11-21-style.md). Check a row after the component reads the value and its verdict passes.

| Style | Controls and fields | Surfaces, density and component-specific checks |
| --- | --- | --- |
| Vega | Reference heights 24/32/36/40. Toggle padding 10 at each supported size. | Nav viewport lg, detached popup md, panel padding 8 with 10 on the right, small shadow. |
| [ ] Nova | Heights 24/28/32/36, lg control corner, capped small corners, sm label 12.8, sm glyph 14. Disabled field fill and all-colour transitions. | Card and dialog padding 16, tinted footer bars, menu rows 6 × 4. Empty title 14. Close offsets 8/12. Slider track/thumb 4/12 and expanded hit target. |
| [ ] Maia | Button padding 10/12/12/16. Stadium controls, xl multiline corners, tinted outline fields. | Boxed accordion, floating drawer, card 2xl, modal 4xl, popup shadow 2xl. Menu rows 12 × 8, progress and slider track 12. Check nested nav corners and right padding. |
| [ ] Lyra | Heights 24/28/32/36, square corners, size 12 including narrow fields, focus ring 1. Keep radio and switch round. | Flush menus, compact density, card footer divider. Square slider thumb, expanded hit target. Nav content padding 4. Check per-role leading and close offsets 8/12. |
| [ ] Mira | Heights 20/24/28/32, gap 4, glyphs 10/12/14/16. Compact relaxed text, narrow field 14, field padding 8 × 2, focus 2 at 30%. | Boxed accordion, floating drawer, tabs height 32, alert-dialog gap 12. Smaller switch, kbd text 10. Menu content padding 4, rows 8 × 4. Keep check indicator space. |
| [ ] Luma | Stadium controls, filled fields, field transition includes fill, ring alpha 30%. | Card 4xl with md shadow, large popup shadows, boxed accordion, floating drawer. Wide switch thumb, slider thumb 24 × 16. Check nav panel padding 10 with 12 at right and 3xl viewport. |
| [ ] Rhea | Heights 24/28/32/36. Button padding 10/12/12/16, independent toggle padding. Filled fields, select x 12, 200 ms transitions. | Capped modal and card radius, card padding 20, floating drawer with the shared overlay fade. Check nav surface corners, menu button size, secondary hover and thumb shadows. |
| [ ] Sera | Heights 28/36/40/44, button padding 12/16/24/32, square corners. STY-SERA depends on GUI-TEXTCASE for uppercase app-supplied button and badge labels and card titles. Underline fields, square switch, separate OTP slots. | Text-only badge, alert accent stripe, card padding 32, field-group gap 40. Menu rows 12 × 8, slider and progress tracks 2, filled close buttons, extra description spacing. |

## Design shape

D186 compares a TextRole, Tone, Corner or structural enum as one typed value, including its discriminant and arguments. Each residual row records the upstream hook, its eight style cells in preset order, the candidate role or scale, and the architecture decision. An absent utility is recorded as `no override`. A `drift` note identifies a committed value that differs from the upstream hook. The design-leaves metric counts the expanded Debug fields.

STY-SERA introduces the design review’s `AlertKind` example when the alert reads its accent stripe. It also introduces the 18 px checkbox size with its component reader. Both values use their shared treatment in the first seven sheets.

Compare spacing across all eight sheets in Vega, Nova, Maia, Lyra, Mira, Luma, Rhea, Sera order. Table cells, panel links and the ordinary outer edge of block addons use the shared inset (8, 8, 12, 8, 8, 12, 8, 12 px). Rhea top-level links use 10 px horizontally and 6 px vertically. Luma and Sera block addons use 14 px at the outer edge with a direct input and 14 px at the facing edge with a border. The other six styles use the shared inset for those conditions. Toggle padding has three selectable sizes, small, default and large.

The concentric command input uses `corner.inset(px, theme)`. The caller supplies the subtree theme so capped and custom corners resolve at the correct radius.

## Values to enter for each new field

The table gives logical pixels and named radius/shadow steps. An equals sign repeats the Vega cell. A slash separates tuple members. Toggle padding uses sm/default/lg because the Toggle API has those three sizes.

| Field | Vega | Nova | Maia | Lyra | Mira | Luma | Rhea | Sera |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| input_group.addon_key (fill, padding_x) | muted, 4 | = | muted-foreground/10, 6 | = | muted-foreground/10, 4 | muted-foreground/10, 6 | muted-foreground/10, 6 | muted-foreground/10, 6 |
| select.min_width | 144 | 144 | 144 | 144 | 128 | 144 | 144 | 144 |
| item_small_padding (vertical px, horizontal adds 2) | 10 | 10 | 12 | 10 | 10 | 12 | 12 | 12 |
| item_xs.inset_y (x = y + 2) | 8 | 8 | 10 | 8 | 8 | 10 | 8 | 10 |
| item_xs.gap | 8 | 8 | 10 | 8 | 10 | 10 | 8 | 10 |
| item_xs.content_gap | 0 | 0 | 2 | 0 | 2 | 2 | 2 | 2 |
| item_xs.description_size | xs | xs | sm | xs | xs | sm | sm | sm |
| nav.viewport / shadow | lg/sm | = | 2xl/2xl | none/sm | xl/md | 3xl/lg | 2xl/lg | none/md |
| nav.padding / padding_right | 8/10 | 4/4 | 10/12 | 4/4 | 6/6 | 10/12 | 6/6 | 10/12 |
| nav.trigger_padding | 16/8 | 10/6 | 18/10 | 10/6 | 10/6 | 18/10 | 10/6 | 18/10 |
| nav.trigger_text and menubar.trigger_text | 14 medium | = | = | 12 medium | 12 relaxed medium | = | = | = |
| menubar.trigger_corner | sm | sm | xl | none | md minus 2 px | 2xl | 2xl | none |
| menubar.trigger_padding | 8/4 | 6/2 | 8/3 | 6/3.2 | 8/3.4 | 8/3 | 6/2 | 8/3 |
| toggle_padding | 10/10/10 | = | 12/12/16 | = | 8/8/10 | 12/12/16 | = | 16/24/32 |
| dialog.max_width / alert_max_width / alert_gap | 512/512/16 | 384/384/16 | 448/448/24 | 384/384/16 | 384/384/12 | 448/448/24 | 448/448/24 | 448/448/24 |
| empty.media_corner / header_gap / content_gap | lg/8/16 | lg/8/10 | = | none/8/10 | md/4/8 | xl/8/16 | xl/8/16 | none/8/16 |
| empty.title | 18 medium tight | 14 medium tight | = | 14 medium normal | 14 medium tight | = | = | 18 semibold wider uppercase |
| empty.description_top | 0 | = | = | = | = | = | = | 2 |
| code_block.action_inset / action_inset_small | 8/6 | 8/6 | 12/8 | 8/6 | 8/6 | 16/8 | 12/8 | 12/8 |
| tabs.list_corner / list_padding / active_shadow | lg/3/sm | = | 4xl/3/none | none/3/none | lg/3/none | full/4/none | 2xl/3/none | none/4/none |
| slider.thumb_fill / thumb_border / thumb_border_width / thumb_shadow | white/primary/1/sm | white/ring/1/none | = | white/ring/1/none | white/ring/1/none | white/clear/0/md | white/clear/0/md | primary/clear/0/none |
| switch.thumb_shadow / checked_offset / unchecked_offset | none/−2/0 | = | = | = | = | sm/−8/0 | sm/−4/0 | none/+2/1 |
| sidebar.focus_ring / adornment_top (sm/default/lg) | 2 and 4/6/10 | = | 2 and 4/8/10 | = | = | 2 and 4/8/10 | 3 and 4/6/10 | 2 and 4/8/10 |
| tooltip.side_shift | 0 | 0 | 1.5 | 0 | 0 | 1.5 | 1.5 | 0 |

Vega retains its existing dialog width, alert-dialog gap and floating code-action insets. The pinned sheet declares 448, 24 and 12/8 for those values. The Vega column records the native defaults used by its existing callers.

## Structural family handoff (D177)

- **STY-FRAME-A** owns `AccordionFrame` and `DrawerFrame`. Maia, Mira, Luma and Rhea need the bordered, clipped accordion with a muted/50 open row and floating drawers inset by 8 px. Check each sheet's `cn-accordion-{item,trigger,content}` and `cn-drawer-content` for corners and padding. The remaining styles use divided rows and edge drawers. Keep the open item and focused trigger mounted through the switch. The pinned React drawer base applies enter and exit fades in all eight styles. None of the overlay hooks overrides the motion. This supersedes the earlier Vue observation about Rhea.
- **STY-FRAME-B** owns card and dialog footer treatment. Nova extends the footer to the edges, with a top border, muted/50 fill and 16 px padding on cards, dialogs and alert dialogs. Lyra gives the card footer a top border with 16 px padding. Check the footer and parent bottom inset together against `cn-card-footer`, `cn-dialog-footer` and `cn-alert-dialog-footer`.
- **STY-FRAME-C** owns fields, menu frames and OTP slots. Luma and Rhea use input/50 fills with transparent field borders. Their OTP slots retain input borders. Sera shows a bottom border, and its OTP group uses individual underlined slots 4 px apart. Lyra uses flush menu panels, zero vertical separator margins and a bottom border on command input. Compare the field, OTP and menu rules in §3.8.5–9 under focus, invalid, disabled and dark states.

## Public API additions

Paths below start at `Design.parts`. Each listed field also has a setter with the same name. `DesignHandle::nav()` and `DesignHandle::toggle_padding()` read the two new reactive groups.

| Owner | Added fields | Vega defaults in field order |
| --- | --- | --- |
| `Parts` | `nav`, `toggle_padding` | `NavParts` below, 10 px at every toggle size |
| `NavParts` (new, with `Default`) | `viewport`, `padding`, `padding_right`, `shadow`, `trigger_padding`, `trigger_text` | lg, 8, 10, sm, [16, 8], 14 medium |
| `MenubarParts` | `trigger_text`, `trigger_padding`, `trigger_corner` | 14 medium, [8, 4], sm |
| `DialogParts` | `max_width`, `alert_max_width`, `alert_gap` | 512, 512, 16 |
| `EmptyParts` | `media_corner`, `header_gap`, `content_gap`, `title`, `description_top` | lg, 8, 16, 18 medium tight, 0 |
| `CodeBlockParts` | `action_inset`, `action_inset_small` | 8, 6 |
| `TabsParts` | `list_corner`, `list_padding`, `active_shadow` | lg, 3, sm |
| `SliderParts` | `thumb_fill`, `thumb_border`, `thumb_border_width`, `thumb_shadow` | white, primary, 1, sm |
| `SwitchParts` | `thumb_shadow`, `checked_offset`, `unchecked_offset` | none, −2, 0 |
| `SidebarParts` | `focus_ring`, `adornment_top` | 2, [4, 6, 10] for small/default/large |
| `TooltipParts` | `side_shift` | 0 (the left/right displacement in addition to the shared arrow inset) |

Stage 2 registers each complete preset in `design.rs` using `presets!`. Its unit scenario switches from a custom control height to each built preset, then checks the same toggle's height, identity, and setup/unmount counters. Each preset uses a full struct literal so a missing required field fails compilation.

## T1 theme coverage

The palette API enumerates seven bases and seventeen accents. ThemeSpec also accepts the base's own unaccented palette and normalizes radius by style. It represents 24 font families with a separate inherited or explicit heading choice. The verdict builds Lucide and the four feature-gated icon libraries. Menu accent selects subtle or bold palette roles.

Three POST-RELEASE issues cover font verdicts beyond Inter and Geist Mono, rendering inverted/translucent menu colours, and using the active icon library for component-owned glyphs. For example, the dialog constructs an X directly and the navigation menu constructs its chevron directly. Radius supports default, none, small, medium and large, with style-specific normalization. The theme-value tests check seven distinct base palettes and seventeen distinct accent primaries. A visual verdict over every base/accent combination remains unverified.

## Round 2

The Luma slider thumb measures 24 × 16 horizontally and 16 × 24 vertically. Its first dimension determines travel along the rail, and its second centers the thumb across the rail. The regression scenario switches a mounted slider to an 8 px track and the rectangular thumb, then checks both dimensions and both coordinates at 25% in each orientation. The original implementation failed the vertical size assertion.

The shared text-role conversion applies size, line height, weight, tracking and font family. The preset scenario inspects the shaped labels for navigation, menubar, button, badge, alert title, card title and body, and empty title. It also measures the navigation label before and after changing only its tracking. Before the fix, the label kept 0 em tracking when the role requested 0.1 em. The keyboard key uses the same conversion for its size-derived role.

Navigation and menubar triggers and alert, card and empty titles apply case to component-owned strings. **Sera depends on GUI-TEXTCASE** for inherited uppercase on app-supplied button and badge children and supplied card title text. The upstream Sera navigation trigger, menubar trigger and alert title use sentence case. The engine task owns the inherited case contract for arbitrary descendants. [Issue ledger](../issues.tsv) · [Upstream typography inventory, §3.8.4](../research-2026-11-21-style.md)

All 18 targeted tests passed plain and cold. The Vega run covered 33 demos across nine pages and scored 100/100. Each per-demo score matched its committed baseline and each native PNG matched its previous light, default-theme capture byte for byte. The 69 measurement cases recorded zero regressions, and `tools/check.sh` passed.
