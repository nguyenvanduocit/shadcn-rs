# Design shape review: are the seven styles improving `Design` or encoding themes into it? (architect, 2026-12-03)

Scope: the uncommitted `Design` growth on top of STY-FRAME (`0d5c8aac`) and STY-FIELDS (`0d98b444`), in
`crates/shadcn/src/design.rs`, `design/{parts,handle,vega,nova,maia,lyra}.rs`. Measured against ADR-0022 (typed style),
`docs/m10/styles-brief.md` and `styles-fields.md`. Values were checked against the upstream React sheets
(`references/shadcn-ui/apps/v4/registry/styles/style-*.css`, pin `45bbf9ba`). Under D185 these sheets are the verdict
reference, and they replace the shadcn-vue pin `d1bf1b3` that the styles brief still cites.

## Short answer

The engine is not adapted per theme. No production component branches on a style name, and every value goes
through a typed `Design` read. The data model is drifting, though. ADR-0022 bet that roles explain most cells, with
`parts` as a small residual: "Corners. Eleven roles fit 91%", "Text. Twelve roles fit 95%", "Density. Two container
densities, mapped step by step", and "The rest is component-specific", followed by a closed list of surface corners,
switch, slider, checkbox, progress and kbd geometry, and about 30 structural rules (ADR-0022 lines 47–66). The current
round grows the residual and leaves the ladders alone. It adds one field named after a component and a CSS class each
time a hardcoded vega value turns up:

| | at `0d5c8aac` | now (uncommitted) |
|---|---|---|
| `pub` fields in `design/parts.rs` | 155 | 227 (+72) |
| `pub` fields in `design.rs` | 104 | 113 (+9) |
| leaves each style const sets (my parse of the consts) | n/a | vega 319, nova 320, maia 318, lyra 305 |
| const length | n/a | vega 523, nova 560, maia 604, lyra 513 lines |

At this rate mira, luma, rhea and sera each write about 320 numbers by hand. A good share of them are already
determined by a ladder that the four built styles show, as measured below.

## Evidence (parse of the four built consts, 284 leaves common to all four)

- **54 leaves follow one two-tier pattern**: vega = maia, nova = lyra, and the tiers differ. Examples: `density.card.*`,
  `density.dialog.*`, `density.field_set_gap` and `parts.questionnaire.root_gap` are all 24/16/24/16.
  `density.popover.*`, `density.hover_card`, `parts.accordion.content_bottom` and `parts.empty.content_gap` are all
  16/10/16/10. Then `field_gap` 12/8, `pagination_gap` 4/2, `pagination_step_inset` 8/6, `breadcrumb_gap` 10/6 and
  `breadcrumb_item_gap` 6/4 (vega.rs:174–176, nova.rs:177–179, vega.rs:234, nova.rs:235). Upstream shows the same
  split across all eight sheets. `cn-field` is gap-3 in vega, maia, luma, rhea and sera, and gap-2 in nova, lyra and
  mira. `cn-field-set`, `cn-breadcrumb-item`, `cn-pagination-content` and `cn-sidebar-content` split the same way.
  This is ADR-0022's "two container densities, mapped step by step". It is the ladder that `Density` was meant to
  be. Instead, `Density` (design.rs:650–676) is turning into a second `Parts` keyed by component names:
  `breadcrumb_gap`, `breadcrumb_item_gap`, `field_gap`, `field_set_gap`, `legend_margin`.
- **11 leaves share 8/8/12/8 (maia +4)**: `spacing.beside_icon.lg`, `density.table.cell`, `code_block.action_inset`,
  `command.input_start`, `input_group.block_y`, `input_group.inline_x`, `joined_toggle_padding`, `nav.link_padding`,
  `select.trigger_end`, `sidebar.row_padding_x` and `trace.gap`. Four more share 6/6/8/6 with
  `spacing.beside_icon.{xs,sm}`: `input_group.addon_y` and `code_block.action_inset_small`. This is the second
  ladder (row and inner padding, which is roomy in maia, luma, rhea and sera). Six of the new fields copy it as
  numbers.
- **Corners carry almost no information in the square styles.** 43 of lyra's 44 `Corner` leaves are `None` or
  `Px(0.0)` (lyra.rs; the one exception is `switch.corner: Full`, lyra.rs:450). Lyra also already sets
  `corners: Corners::SQUARE` (lyra.rs:68), and `ThemeSpec::in_style` forces radius `none` for lyra and sera
  (theme/spec.rs:233–239). Squareness is therefore stated three times, and the per-part corner fields restate it 43
  times.
- **Fields that equal a role or a derivation in all eight upstream sheets**, so they are not new design
  dimensions:
  - `joined_toggle_corner` (parts.rs:147) equals `corners.control`. Upstream `cn-toggle-group-item` uses
    `first:rounded-l-{md,lg,3xl,none,md,3xl,2xl,none}` beside `cn-button` `rounded-{md,lg,4xl,none,md,4xl,2xl,none}`.
    The pairs 3xl and 4xl both render as stadiums at control height, which is the rule ADR-0022 already uses for
    luma.
  - `carousel_arrow_corner` (parts.rs:111) is `Full`, except in the square styles, which inherit the button's
    `rounded-none`. Rhea's `rounded-2xl` on a square icon button is a circle.
  - `attachment_media_xs_corner` (parts.rs:115) is always one radius step below `attachment_media_corner`. The
    upstream pairs are lg→md, lg→md, xl→lg, none, md→sm, 2xl→xl, lg→md, none (style-*.css `.cn-attachment-media`,
    style-vega.css:1544). `cn-item-media-variant-image` follows the same rule at xs.
  - `command.input_corner` (parts.rs:560) is concentric: the command corner minus its `p-1` wrapper
    (style-vega.css:357, 365). For vega and nova, xl − 4 px = lg. For maia, 4xl − 4 px on 36 px is a stadium, which
    is what `Full` encodes. For lyra it is none.
- **Defects of shape, independent of the values:**
  - `item_description_leading: Option<f32>` (parts.rs:145) contradicts design.rs:4 ("No field is an `Option`"). It
    also bypasses `Leading`: the value 1.5 is Tailwind `leading-normal`, which `Leading` lacks (design.rs:278–287),
    and lyra's 1.625 is `Leading::Relaxed`.
  - `attachment_insets: [[f32; 3]; 3]` (parts.rs:117) is an unnamed matrix. Lyra's rows are vega's rows shifted one
    size down (lyra.rs:214 against vega.rs:239), which is a size-ladder fact that the matrix hides.
  - Component knobs sit inside role structs:
    - `Elevation.number_field` (design.rs:498) sits in a role struct. Number field is vue-only under D185, and its
      value is Sm in vega and None in the other three.
    - `Field.file_button_height` (design.rs:536) equals `size.sm − 4` in all four built styles. Upstream, mira and
      sera break that rule.
    - `Spacing.icon_sm_glyph` (design.rs:163) is a scalar inside the per-size ladder struct and is 16 in all four.
    - `TextRoles.field_legend: TextStep` (design.rs:390) is half a role.
  - New fields go flat on `Parts` with component prefixes (`pagination_*`, `attachment_*`, `item_*`,
    `joined_toggle_*`, `bubble_padding`, `message_*`, parts.rs:107–147). This breaks "one struct per component"
    (parts.rs:1, design.rs:58), and handle.rs:72–89 turns each one into its own reactive group.
  - Four new fields have no reader outside `design/` at review time: `carousel_arrow_corner`,
    `attachment_media_xs_corner`, `attachment_insets` and `item_description_leading`. They may belong to work still
    in flight. If not, they are dead.

### Classification of the new fields

| Class | Fields | Action |
|---|---|---|
| **A. Genuine design dimensions or structural switches** (vary across styles with no role explaining them; match ADR-0022's residual list) | `QuestionnaireParts` colour states (maia's tinted fills are a real treatment), `alert.icon_top`, `tooltip.side_shift`, `menubar.trigger_text`, `parts.sidebar.group_label` (medium where the menu label is normal in maia; upstream agrees), `item_title`, `kbd` and surface corners that fit no role (`code_block.corner_small`, `trace.corner`, `menubar.corner` until mira is checked), `select.small_corner` (nova's `Capped(Md,10)`) | Keep in the component's struct. Register each in the residual table (§3). |
| **B. Cells of the container-density ladder** (two-tier, vega step to compact step) | `pagination_gap`, `pagination_step_inset`, `density.{breadcrumb_gap, breadcrumb_item_gap, field_gap, field_set_gap}`, `check.radio_gap`, `accordion.content_bottom`, `alert.icon_gap`, `sidebar.{content_gap, menu_gap}`, `select.item_gap`, `menubar.gap`, `message_gap`, `message_content_gap`, `questionnaire.{root_gap, item_gap, choices_gap}`, `trace.body_top`, and the existing `density.card/dialog/popover/hover_card/empty/field_group` | The component writes the vega Tailwind step it renders (`space.s3`), and the style maps steps. A cell that leaves the ladder in some style stays a residual entry. |
| **C. Cells of the row and inner padding ladder** (maia, luma, rhea and sera roomy) | `joined_toggle_padding`, `nav.link_padding`, `sidebar.row_padding_x`, `command.input_start`, `input_group.addon_y`, `code_block.action_inset(_small)`, `select.trigger_end`, `command.{item_padding, heading_padding}` (3 of 4 equal `density.menu.item`), `select.label_y`, `item_small_{padding,gap}`, `bubble_padding`, `sidebar.menu_button_{sm,lg}` | Read `spacing.beside_icon` / `density.menu.item` / a named `inset` step. Do not copy the number. |
| **D. Derivations, not fields** | `joined_toggle_corner`, `carousel_arrow_corner`, `attachment_media_xs_corner`, item image xs corner, `command.input_corner`, `field.file_button_height` (with a residual for mira and sera) | Delete. The component applies the rule: `Corner::down()`, `Corner::inset(px)`, `corners.control`, or `Full` unless square. |
| **E. Shape fixes** | `item_description_leading`, `attachment_insets`, `elevation.number_field`, `spacing.icon_sm_glyph`, `text.field_legend`, flat `Parts` prefixes | Use `Leading` (add `Normal`). Use a named struct by size. Move `number_field` to `parts.number_field`. Move `icon_sm_glyph` into the icon-button part. Make `field_legend` a full `TextRole`. Give each component one struct. |

My estimate is that classes B–D cover about 45 of the 81 new leaves. Class A is the honest residual. With only four
styles built, some matches are coincidences of the two-tier pattern: `parts.empty.glyph` equals the 24/16 "section"
vector by accident. That is why the check in §3 judges against all eight sheets before it turns into a gate.

## 2. Target shape

Prior art. Upstream has no style-level variables. Each sheet is about 440 hand-written `.cn-*` rules, and the only
variables are the theme tokens plus a few component-local ones (`--card-spacing`, `--cell-size`, `--drawer-inset`).
So a "handful of scales" is our own consolidation and cannot reproduce every cell. Material 3 is the closest model.
Its component tokens are typed references into system scales (`FilledButtonTokens.ContainerColor =
ColorSchemeKeyTokens.Primary`, `ContainerElevation = ElevationTokens.Level0`;
references/androidx/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FilledButtonTokens.kt:22–26).
Only true dimensions are literals there. Flutter shows the limit of one global knob: `VisualDensity` is a single
4 px interval applied to constraints (references/flutter/packages/flutter/lib/src/material/theme_data.dart:3183,
3307–3315), and upstream's compact tier is not one offset (24→16, 16→10, 12→8, 4→2). That confirms ADR-0022's "step
by step, not one factor".

The shape, which is ADR-0022 as written, made concrete:

```text
Design {
  name
  // Scales: each a short ladder that the style sets, about 45 numbers in all
  size:    BySize<f32>          heights (exists)
  spacing: Spacing              control padding ladder (exists) + inset steps (row/inner padding, the roomy axis)
  space:   Space                NEW: container ladder, keyed by vega's Tailwind step (s0_5 s1 s1_5 s2 s2_5 s3 s4 s5 s6 s7 s12),
                                value = this style's px. Regular styles are the identity; compact maps 6->4, 4->2.5, 3->2…
  corners: Corners              roles (exists); Corner gains down() and inset(px) derivations
  text:    TextRoles            roles (exists); Leading gains Normal
  focus, elevation (roles only), motion, colors
  // Structural switches: enums and bools, about 25 (FieldKind, MenuFrame, AccordionFrame, DrawerFrame, Footer,
  // AlertKind, BadgeKind, OtpSlots, …), where they live today
  parts:   Parts                residual only: one struct per component, each leaf registered (§3)
}
```

Rules that make this work:

1. **A component writes the key; the style writes the scale.** "Pagination gap is `space.s1`" is a value all eight
   styles share, so it lives in `pagination.rs` (design.rs:5: values all eight share are written once, in the
   component). The style only says what `s1` is.
2. **A part field exists only when the eight sheets disagree with every key.** That covers the cell's role, its
   ladder step and its derivation.
3. **Part fields are typed references where possible.** Use `Corner` steps, `TextRole`, `ShadowStep`, `Tone`, and
   later a `Gap::{Space(Step), Px(f32)}` if residual gaps turn out to be mostly on-ladder. Never an `Option`, never an
   anonymous array of arrays.

Expected result: a new style sets about 45 scale numbers, about 25 switches, and its residual. The residual should
end up near ADR-0022's list, which is surface corners, geometry of switch, slider, check, progress and kbd, and frames.
That is about 100–150 leaves against today's 320. Revisit condition: if the four new styles still put more than 40%
of their leaves in the residual after the ladders exist, the ladder bet has failed for spacing. The honest shape is
then Material-style per-component tokens, and `Space` should be removed rather than kept as an unused abstraction.

Performance: none. Reads go through the same `Computed` groups (handle.rs:17–47), a style switch still does 0
renders, and nothing changes on a per-frame path. Grouping per component reduces the group count.

## 3. Machine check

All three checks live in shadcn and run in `tools/check.sh`. None of them reads CSS (research §9). The eight
upstream values are entered by hand once per field, as the research did.

1. **`design::tests::shape`, a unit test over `BUILT_PRESETS`.** It flattens each preset through its derived
   `Debug` (`{:#?}`) into `path → value`. No proc-macro and no new crate are needed.
   - *Duplicate.* A `parts.*` or `density.*` leaf whose value matches a scale leaf (`size`, `spacing`, `space`,
     `corners`, `text`, `elevation`) in every built preset fails with `parts.X equals spacing.beside_icon.lg in all N
     styles: read the role`. Exceptions are rows marked `coincidence` in the registry.
   - *Shared.* A `parts.*` leaf equal in all eight presets fails with `shared by all eight: write it in the
     component`. The four built styles already have 43 such leaves (e.g. `switch.track`, `badge.height`,
     `kbd.height`). They are legitimate only if mira, luma, rhea or sera vary them, which `styles-fields.md` says
     several do.
   - *Shape.* No `Some(`/`None` leaf of an `Option` field outside the registry (today's `card.body`,
     `input_group.button_sm` and `item_description_leading` must be listed or fixed). No `[[` arrays. No field
     whose name starts with a component module name from `lib.rs` (read with `include_str!`) inside `Density`,
     `Spacing`, `Elevation`, `Field`, `TextRoles` or `Corners`.
   - *Gating.* Shape is a gate now. Duplicate and Shared print a report while fewer than six presets exist, because
     two-tier coincidences are common with four, and become gates from six presets on.
2. **Residual registry `crates/shadcn/src/design/residual.tsv`.** It has one row per `parts.*` leaf path with these
   columns: path, upstream hook (`cn-…` in the React sheet), the eight upstream values, the role or ladder it was
   tested against, and the decision id. The test fails on an unregistered leaf and on a row that names no leaf. A new
   row needs a `guard.py decide --as architect architecture` id. That is the cap: adding a design dimension becomes a
   recorded decision, not a side effect of a verdict gap.
3. **`score.py` rows.** These are recorded, not gated: `design-leaves` (max per preset), `parts-residual` (registry
   rows), and `parts-unread` (part fields with no reader outside `design/`, found by grep). Add a ratchet to
   `parts-unread`: it must be 0 at each family-done row.

Review checklist line, added for the reviewer role: "A new `Design` field lists the eight upstream values and names
the role or ladder it does not fit; otherwise IMPORTANT."

## Verdict

The work is making the framework better in what it guarantees: typed values, live reads, 0-render switches and no
style branches. It is starting to encode themes in its shape. About half of the 81 new leaves are cells of the two
ladders ADR-0022 already named, or derivations of existing roles, copied as per-component numbers. This is a drift
from ADR-0022's implementation, not a new standing decision, so it needs no new ADR. It needs the ladder that ADR-0022
described and a check that keeps the residual honest. It is cheap to fix now, before mira, luma, rhea and sera
multiply it four times.

Decision to record (proposed; not yet in `docs/decisions.tsv`, since this task writes one file):
`architect architecture "Design part fields are residual only: a cell that matches a role, a ladder step or a
derivation across the eight upstream sheets is read from it; container spacing is a Space ladder keyed by vega's
step; every parts leaf is registered with its eight values" "ADR-0022 roles/ladders; 54 of 284 leaves follow one
two-tier pattern, 43/44 lyra corners are none; keeps new styles to scales + switches + residual"`.

## Consolidation plan (the style engineers keep working)

**Now, effective immediately; no claim changes and no stop:**
1. Before you add a field, read the cell in all eight React sheets (`references/shadcn-ui`, `45bbf9ba`, D185), not
   only your style's sheet. If the eight values equal an existing role (`spacing.*`, `density.menu.item`,
   `corners.*`, `text.*`, `size`) or a derivation in class D, read that role. Do not add a field.
2. If the values follow the compact tier (vega, maia, luma, rhea and sera against nova, lyra and mira), you may still
   add the field for now. Put it in the component's own struct, never in `Density`, `Spacing`, `Elevation`, `Field`
   or `TextRoles`, and never flat on `Parts`. Begin its doc comment with `Ladder: space s<vega step>.` so the
   consolidation maps it mechanically.
3. Typed only: `Corner`, `TextRole`, `Leading`, `ShadowStep` or `BySize`. No `Option` and no nested arrays.
4. In your hand-off, list each field you added with its eight values.

**Task STY-SHAPE: one engineer, port lane, cap 2.** It starts after STY-NOVA, STY-MAIA and STY-LYRA write their
baselines, and before STY-MIRA, STY-LUMA, STY-RHEA and STY-SERA start. It claims `design.rs`, `design/*` and each
component file it touches through the orchestrator.
1. Land `design::tests::shape` with Shape as a gate and the rest in report mode, plus `residual.tsv`.
2. Delete the class D fields and add `Corner::down`, `Corner::inset` and `Leading::Normal`. The components apply the
   rules.
3. Add `Space`. Move the class B leaves and `Density`'s component-named fields onto steps. Leaves that leave the
   ladder become registered residuals.
4. Point the class C leaves at `spacing` and `density.menu.item` steps, or at a named inset step.
5. Make the class E shape fixes. Use one struct per component, and one handle group per component.

Acceptance:
- vega native PNGs byte-identical on every touched demo;
- the nova, maia and lyra verdicts at or above their baselines;
- `score.py --measure` with no REGRESS, and the `design-leaves` row recorded before and after;
- a run-time switch across all built presets still doing 0 renders.

The new four styles then fill scales, switches and registered residuals. Duplicate and Shared become gates at six
presets.

Files: `crates/shadcn/src/design.rs`, `crates/shadcn/src/design/{parts,handle,vega,nova,maia,lyra}.rs`,
`crates/shadcn/src/theme/spec.rs`, `docs/adr/0022-*.md`, `docs/m10/styles-brief.md`, `docs/m10/styles-fields.md`,
`references/shadcn-ui/apps/v4/registry/styles/style-*.css`.
