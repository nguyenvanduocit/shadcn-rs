# STY-SHAPE round 1 — FAIL

Three IMPORTANT findings. The first affects the design contract for the remaining presets. The second affects today's inventory. The third affects enforcement of future additions.

## 1. One inset cannot represent all eight sheets (systemic, D186)

The migration merged table-cell, navigation-link and input-group block padding into `Spacing.inset: f32` (`design.rs:168`). The first four presets agree. Two counterexamples show why selecting that role from the first four loses information.

- A top-level Rhea navigation link needs 10 px horizontally and 6 px vertically (`style-rhea.css:1002–1004`, `px-2.5 py-1.5`). Rhea's table cell uses 8 px. `navigation_menu.rs:453–473` applies the one scalar to all four sides, and `navigation_menu.rs:490–500` mounts it as the top-level link. Setting the scalar to the correct horizontal value produced a 40 × 40 link around a 20 × 20 child. The reference requires 40 × 32. This fails plain and cold.
- In Luma and Sera a block-start input-group addon has 12 px default top padding, 14 px top padding with a direct input, and 14 px bottom padding with a bottom border. `input_group.rs:548–559` applies the same scalar to both edges and both input contexts. The extracted sheet values below verify the conflict even before either preset ships.

Keep independent axes and conditional values where the eight-cell comparison diverges. Preserve the matching built-preset values.

```rust
use gui::prelude::*;
use shadcn::*;

#[test]
fn rhea_link_axes() {
    let mut s = gui::Scenario::measuring(|| {
        navigation_menu().child(navigation_menu_list().child(navigation_menu_item("link")
            .child(navigation_menu_link(false, |()| {}).child(gui::div().width(20.0).height(20.0)))))
            .into_element()
    }, 400, 200, 1.0).unwrap();
    s.act("Rhea horizontal inset", || use_design().update(|d| d.spacing.inset = 10.0));
    s.settle().unwrap();
    let link = s.last().nodes.iter().find(|n| n.name == Some("navigation-menu-link")).unwrap();
    let b = link.bounds(gui::inspect::OUTSIDE);
    assert_eq!((b.width, b.height), (40.0, 32.0));
}
```

```text
test rhea_link_axes ... FAILED
  left: (40.0, 40.0)
 right: (40.0, 32.0)
```

```sh
python3 - <<'PY'
from pathlib import Path
import re
root = Path('crates/shadcn/verdict/react/.shadcn-ui/apps/v4/registry/styles')
for name in ('luma', 'sera'):
    css = (root / f'style-{name}.css').read_text()
    rule = re.search(r'\.cn-input-group-addon-align-block-start \{([^}]+)', css)[1]
    values = [float(re.search(pattern, rule)[1]) * 4 for pattern in
              (r'\spt-([\d.]+)', r'group-has-\[>input\]/input-group:pt-([\d.]+)',
               r'\[\.border-b\]:pb-([\d.]+)')]
    print(name, values)
    assert len(set(values)) > 1
PY
```

```text
luma [12.0, 14.0, 14.0]
sera [12.0, 14.0, 14.0]
```

## 2. The zero-unread count includes an unreachable toggle size (systemic, D186)

`design/parts.rs:162` stores four toggle paddings. `design/residual.tsv:193` registers XS against the default-size hook, duplicating its eight cells. Both production size mappings can select only Sm, Default or Lg (`toggle.rs:148–152,226` and `toggle_group.rs:136–140,162–167`). `tools/score.py:267–268` credits a call to `.get(...)` as a reader for every size. Running `reads_part(reader_source(file), "toggle", ["padding", "xs"])` over the top-level shadcn sources returned exactly `['toggle.rs', 'toggle_group.rs']`.

Changing only XS to 100 px left every supported size unchanged. Changing the three reachable cells to 100 px widened every toggle. Remove the unreachable cell and its registry row; check reader reachability for the actual domain.

```rust
use gui::prelude::*;
use shadcn::*;

#[test]
fn toggle_size_readers() {
    let mut s = gui::Scenario::measuring(|| gui::div()
        .children([ToggleSize::Sm, ToggleSize::Default, ToggleSize::Lg]
            .map(|sz| toggle(ToggleVariant::Default, sz))).into_element(), 500, 200, 1.0).unwrap();
    let widths = |s: &gui::Scenario| s.last().nodes.iter().filter(|n| n.name == Some("toggle"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE).width).collect::<Vec<_>>();
    s.settle().unwrap();
    let initial = widths(&s);
    s.act("only xs", || use_design().update(|d| d.parts.toggle.padding.xs = 100.0));
    s.settle().unwrap();
    let xs = widths(&s);
    s.act("reachable sizes", || use_design().update(|d| {
        d.parts.toggle.padding.sm = 100.0;
        d.parts.toggle.padding.default_size = 100.0;
        d.parts.toggle.padding.lg = 100.0;
    }));
    s.settle().unwrap();
    println!("initial {initial:?}, xs {xs:?}, controls {:?}", widths(&s));
    assert_eq!(initial, xs);
    assert!(widths(&s).iter().all(|&w| w >= 200.0));
}
```

```text
initial [32.0, 36.0, 40.0], xs [32.0, 36.0, 40.0], controls [200.0, 200.0, 200.0]
test toggle_size_readers ... ok
```

## 3. Shape accepts an unregistered optional scale field (local, D186)

`design/tests.rs:18–19` records the declared type as source text. Line 145 checks only the prefix `Option<`. A fully qualified Rust option therefore skips registration. Lines 199–211 compare only `parts.*` with the registry. A field in `Spacing` passes both checks. The fixture below invokes the production test unchanged with a real optional scale field and an empty registry. Expect rejection for `Spacing.probe`. The gate passed.

```rust
mod actual_gate {
    #[derive(Debug)]
    pub struct Design { pub spacing: Spacing }
    #[derive(Debug)]
    pub struct Spacing {
        pub probe: std::option::Option<f32>,
    }
    const BUILT_PRESETS: &[(&str, Design)] =
        &[("vega", Design { spacing: Spacing { probe: None } })];
    mod implementation {
        macro_rules! include_str {
            ("../design.rs") => { "pub struct Design {\n    pub spacing: Spacing,\n}\npub struct Spacing {\n    pub probe: std::option::Option<f32>,\n}" };
            ("parts.rs") => { "" };
            ("residual.tsv") => { "path\thook\tvega\tnova\tmaia\tlyra\tmira\tluma\trhea\tsera\ttested_against\tdecision\tnote" };
            ($p:literal) => { std::include_str!($p) };
        }
        include!("../src/design/tests.rs");
    }
}
```

```text
design-leaves 1
test actual_gate::implementation::shape ... ok
```

In separate negative controls, the gate rejected an added unregistered part, a registry row with only seven populated style cells, an ordinary unqualified Option, a nested array, and an unapproved component-prefixed scale field.

## Other checks

- Compared the old literal values for 17 moved density, spacing and part cells against their ladder replacements in Vega, Nova, Maia and Lyra. All matched. Checked the single-hook registry utility strings against the corresponding rules in the eight pinned sheets, including the alert and attachment rows.
- The four-preset toggle scenario passed plain and cold. An independent mounted-root counter and component stats recorded zero additional root renders, setups or unmounts across Nova → Maia → Lyra → Vega.
- The pinned public API checker matched the shadcn snapshot. The Vega alert verdict on port 5720 scored 100 on both demos. A fresh default alert script PNG matched the saved pre-task PNG byte for byte.
- The temporary integration repro was deleted. The full verdict and measurement suite were outside this review run.

## Round 2

**PASS.** All three round-1 findings are FIXED. The four independent repro tests and seven focused library tests passed both plain and with `GUI_COLD_CHECK=1`.

1. **Finding 1 — FIXED.** With Rhea’s `[10, 6]` padding, the 20 × 20 child measured `Rhea 40 x 32` at the link boundary. The original sheet extraction returned `[12.0, 14.0, 14.0]` for both Luma and Sera. The block-addon regression measured both ends for direct input, textarea and custom content. It observed 14 px on the direct-input outer edge, 12 px for the other controls and 15 px on the facing edge including its 1 px border.
2. **Finding 2 — FIXED.** The XS field and registry row are gone. The production reader query returned `xs []` and `['toggle.rs']` for each supported size. A generic `.get(mapped_key)` received zero credit. The recreated toggle repro printed `initial [32.0, 36.0, 40.0], controls [200.0, 200.0, 200.0]`. The permanent distinct-padding regression also verified widths of 100, 120 and 140 px.
3. **Finding 3 — FIXED.** Running the original qualified-Option fixture through `shape()` produced `unregistered Option Spacing.probe`. A separate non-parts scale produced `unregistered Option Extra.probe`, `nested array Extra.probe` and `component field Extra.button_offset` for its three negative controls. The permanent negative tests cover the same cases.

Compared the moved link padding, switch off-fill and slider track-fill with their pre-task literals in Vega, Nova, Maia and Lyra. All matched, including the dark switch alpha. The four-preset mounted-toggle regression passed in both modes.

On port 5720, the Vega navigation-menu and input-group browser verdict scored 98/100 across 12 demos, all passing. All 12 fresh native PNGs matched their counterparts under `target/sty-shape-raw-before` byte for byte. Deleted the temporary integration repro.
