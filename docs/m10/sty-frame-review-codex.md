# STY-FRAME round 1

**A passes. B has one IMPORTANT finding. C has two IMPORTANT findings.**

### B · A card loses its bottom inset when its footer section returns empty

At `crates/shadcn/src/card.rs:210`, building a footer sets the card's presence flag. At line 177, `CardSection::wrap` lets the caller decide whether to place the built section. The flag stays set even when the wrapper returns an empty element. Nova and Lyra both use `has-data-[slot=card-footer]:pb-0` on the card, so a card with no mounted footer should keep its normal bottom inset.

I mounted an auto-height card inside a div with body content followed by `section.wrap(div(), |p| p.footer(|f| f.child("Action")), |_| gui::Element::Empty)`. With `Footer::Bar` and 16 px card padding, the frame contained zero footer nodes. The measured distance from the body bottom to the card bottom was **0 px**, expected **16 px**. Cover the absent and present states of a conditional footer section in the regression scenario.

### C · A Lyra select retains the rounded Vega popup

At `crates/shadcn/src/select.rs:375`, `content_box` fixes the radius at 8 px and installs a layout border. The flush treatment at line 464 changes only the viewport padding. The pinned Lyra `cn-select-content` rule specifies square corners and a 1 px foreground/10 ring outside the box.

I mounted an open select with one option, switched its design to `MenuFrame::Flush` and `Corner::None` for the popup, then inspected `select-content`. The frame had **8 px radius, 1 px left border and no ring**. Expected **0 px radius, 0 px layout border and a 1 px ring**. Exercise the open select itself in the regression test.

### C · An unrelated menu width edit wakes each mounted command row

At `crates/shadcn/src/command.rs:535`, `Rows::build` installs a reactive horizontal padding closure on each grouped row. It reads the whole menu parts group. Changing only `MenuParts::min_width` therefore reevaluates row padding even when both the frame and computed padding stay the same.

I mounted a command containing one named group in a 400 × 800 scene, switched from padded to flush, settled it, then increased only `parts.menu.min_width` by 1. With two items that width-only frame evaluated **5 bindings**. With twelve it evaluated **15**. The preceding padded-to-flush frames evaluated 6 and 18 respectively. Add the width-only interaction at both row counts to catch the class 13 regression independently of the aggregate app measures.

### Verification

The Vega run on port 5310 covered accordion, card and input. All eight per-demo scores matched `baseline/vega.tsv` exactly. I compared the frame rules at upstream pin `d1bf1b3a` for Maia and Mira accordions and drawers, Nova and Lyra footers, and the Rhea, Sera and Lyra field or menu treatments. The six targeted scenarios passed plain and with `GUI_COLD_CHECK=1`. They exercise design-field switches, including preserved open panel, keyboard focus and typed text, unchanged setup and unmount counts, and light/dark field states.

The latest local measurement rows I inspected recorded 8 bindings for dialog-open, 840 for app/navigate and 27 for app/dialog, all below the pre-edit counts in the brief. The command-row repro exercises a separate interaction. The shared design and API diffs add three public fields and three matching const setters on existing non-exhaustive structs with defaults, consistent with D165. I removed the temporary integration test after running the repros.

## Round 2

All three temporary integration repros passed both plain and with `GUI_COLD_CHECK=1`.

- **B · Card footer — FIXED.** When the wrapper returned `Element::Empty`, the auto-height card had zero footer nodes and 16 px below the body. When the wrapper returned the section, the footer had a 1 px top border and ended 0 px above the card bottom.
- **C · Open select — FIXED.** Switching the mounted select to Lyra’s flush frame and square popup gave `select-content` a 0 px radius at every corner, 0 px layout border on every side and a 1 px ring.
- **C · Command bindings — FIXED.** Increasing only `min_width` by 1 px after switching to flush evaluated 0 bindings with 2 mounted rows and 0 with 12 mounted rows in one named group. Round 1 measured 5 and 15 respectively.

The independent `python3 tools/score.py --measure` run exited **1** across **69 cases**, with **0 failed commands**. It reported one counter rise on the shared tree. `overlay/toast-open` evaluated **12 bindings**, up from **11**. This verification did not establish the cause of that rise.
