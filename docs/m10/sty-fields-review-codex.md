# STY-FIELDS round 1

**Verdict — two IMPORTANT findings.**

1. **The vertical Luma slider draws its thumb sideways.** The pinned Luma sheet specifies a 24 × 16 horizontal thumb and a 16 × 24 vertical thumb. The Reka slider sets the vertical attribute on each thumb. In `slider.rs:247`, the style binding always assigns the first dimension to width. The position calculation at line 212 also uses the unrotated dimensions for travel and centering. I mounted each orientation in a Scenario, switched the design to an 8 px track and a [24, 16] thumb, settled, and read the thumb’s outside bounds. The horizontal assertion passed. The vertical assertion expected (16, 24) and got (24, 16). The setup and unmount counters stayed constant in both cases. Resolve the dimensions for the current axis once and use them for both layout and positioning. [Slider](../../crates/shadcn/src/slider.rs) · [Pinned Luma sheet, line 16](../../crates/shadcn/verdict/.shadcn-vue/apps/v4/registry/styles/style-luma.css#L16)

2. **The navigation trigger ignores its text role’s letter spacing.** The new public `nav.trigger_text` role carries tracking. The binding at `navigation_menu.rs:229` forwards size, leading and weight only. I mounted `navigation_menu_trigger_style(false)` with the text “Navigation label text” and switched its role from normal tracking to `Tracking::Widest`. The measured label width stayed at 136.40625 px, failing the width-increase assertion. Binding the same resolved tracking directly to the label made the assertion pass. The shipped completeness test was green with this defect present because it exercises toggle size and padding only. The menubar trigger uses the same three-property pattern at `menubar.rs:161`. [Navigation trigger](../../crates/shadcn/src/navigation_menu.rs) · [Preset test](../../crates/shadcn/src/design.rs)

## Verification

- The Vega verdict matched the committed per-demo baselines exactly for SliderDemo (100), SwitchDemo (100) and TabsDemo (97).
- The mounted-toggle preset test passed plain and with `GUI_COLD_CHECK=1`. Compiling the actual Vega navigation literal and its struct declaration in isolation succeeded. Removing `padding_right` from the literal produced Rust error E0063. This checks field presence. The tracking repro above demonstrates the separate consumer-coverage gap.
- At upstream pin `d1bf1b3`, the checklist values for navigation trigger padding, menubar trigger padding and default-size toggle padding matched the Mira, Luma and Sera sheets. In that order, the values were Mira (10/6, 8/3.4, 8), Luma (18/10, 8/3, 12) and Sera (18/10, 8/3, 24), in logical pixels.
- The API snapshot adds 93 lines and removes zero. The added fields have setters. The new `NavParts` is non-exhaustive, defaults to the Vega values and exposes plain style data. The verdict directory had no tracked diff.

## Round 2 verify

**PASS. Both round 1 findings are fixed.**

1. **FIXED — vertical Luma slider.** At value 75 on a 240 px vertical rail, switching to Luma geometry produced a 16 × 24 px thumb at (112, 54). Thumb and rail both centered at x = 120. The thumb’s top was exactly one quarter of its 216 px travel from the top of the rail.
2. **FIXED — trigger letter spacing.** Switching only tracking from normal to `Widest` widened the mounted navigation label from 136.40625 to 165.8125 px and the menubar label from 95.625 to 113.828125 px.

Both independent repros and all three `design::preset_tests` passed plain and with `GUI_COLD_CHECK=1`. The repros measured identical geometry in both modes and zero additional setups or unmounts. The temporary PoC was deleted.
