# STY-MAIA independent review, round 1

**Verdict — IMPORTANT findings.**

1. **Switching to Maia executes eight bindings per mounted XS Item.** At `crates/shadcn/src/item.rs:90`, each Item installs its own padding and gap closures. Its content gap and description typography also subscribe per row at lines 195 and 235–236. I mounted identical outline XS Items with a description, settled Vega, cleared the frame reports, switched to Maia, and summed bindings through settlement. One row executed 8 bindings and 32 rows executed 256. The same probe with table cells executed 1 binding at either size. Both results reproduced plain and with `GUI_COLD_CHECK=1`, with zero setups and unmounts. The Item path violates D187’s constant binding budget even when every row uses the same preset.

2. **An XS Item inside an open dropdown retains its standalone padding.** The Maia sheet at `style-maia.css:728` sets the XS Item’s padding to zero inside dropdown-menu content. At `crates/shadcn/src/item.rs:91`, the XS branch applies the standalone insets in every context. I mounted a default-open dropdown containing a menu entry with a default-variant XS Item and a title. The content started 12 px horizontally and 10 px vertically inside the Item’s 1 px border. The expected insets were 0 px on both axes. The geometry assertion failed plain and cold using the public builders without fixture overrides.

3. **An unsized icon inside a Maia Kbd measures 16 × 16 px.** The pinned `style-maia.css:781` assigns 12 × 12 px to descendant SVGs without an explicit size. The public constructor at `crates/shadcn/src/kbd.rs:11` provides text styling but leaves the glyph at its inherited size. I mounted `kbd().child(gui::icon(gui::Icon::Check))` and read the glyph’s outer bounds. It measured 16 × 16 px in both light and dark, plain and cold. A caller must currently size each glyph to reproduce the reference.

4. **Small Item exposes a redundant horizontal inset in the public Design API.** At `crates/shadcn/src/design/parts.rs:235`, `item_small_padding` stores two independently configurable dimensions. `crates/shadcn/src/item.rs:87` reads both. I extracted the horizontal and vertical padding from `.cn-item-size-sm` in all eight pinned React sheets and asserted that horizontal equals vertical plus 2 px. The assertion passed in every sheet. Vega, Nova, Lyra and Mira use 12/10 px. Maia, Luma, Rhea and Sera use 14/12 px. D186 calls for deriving this dimension, as the adjacent XS branch already does at line 92.

All 37 Vega scores across the five requested families equalled their baseline rows, including every ToggleGroup demo. BubbleVariants and DataTable remained below the absolute pass threshold at their existing scores of 1.8 and 57.6. On port 5350, the 11 Maia Kbd and Empty demos scored 99/100 in light and 100/100 in dark. The outline ToggleGroup probe confirmed the 8 px default gap, 36 px height, muted pressed fill, keyboard focus border and ring, and half-opacity disabled item in both schemes. The live Vega-to-Maia switch preserved toggle selection, sorted row identity at the scroll anchor, and scroll offset with zero setups and unmounts. Both `description_with` closures kept a caller’s 64 px width while their design roles changed the text from 12 to 20 px. Docs navigation, sort and filter executed 388, 406 and 1,197 bindings respectively, with zero steady-frame bindings. The narrow scenarios ran plain and with `GUI_COLD_CHECK=1`. The temporary PoC source was removed.

## Round 2

**Verdict — PASS.** All four independent repros passed plain and with `GUI_COLD_CHECK=1`. The measurements below were identical in both runs. Inset pairs give horizontal and vertical padding in logical pixels, excluding the 1 px border.

| Round-one finding | Status | Observed values |
| --- | --- | --- |
| 1. XS Item switch cost | FIXED | Switching Vega to Maia executed 8 bindings for one outline XS Item with a description and 8 for 32. Both switches recorded 0 setups and 0 unmounts. Insets changed from (10, 8) to (12, 10). |
| 2. XS Item dropdown padding | FIXED | In a default-open dropdown, the entry’s `.item(...)` slot measured (0, 0). Explicit `.padding(8.0)` on the slotted Item produced (8, 8). A standalone Item passed through `.child(item(...))` retained (12, 10). |
| 3. Kbd icon sizing | FIXED | In Maia light and dark, an unsized Check measured 12 × 12 px. A sibling Check with an explicit size measured 18 × 18 px. |
| 4. Small Item inset derivation | FIXED | I extracted the insets from all eight pinned React sheets and applied each vertical value to the public scalar field. Native geometry matched each sheet: (12, 10) for Vega, Nova, Lyra and Mira, and (14, 12) for Maia, Luma, Rhea and Sera. A custom vertical inset of 7 produced (9, 7). |

The temporary PoC source was removed after verification.
