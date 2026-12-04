# STY-MIRA round 1 Codex review

**Verdict — findings.** Three corrections affect the deliverables in this round.

1. **IMPORTANT · baseline data.** The final light run fails its own proposed per-demo baseline. At `crates/shadcn/verdict/baseline/mira.tsv` lines 60, 142 and 236, the stored scores exceed the scores in the final 389-demo JSON. The aggregate floor at `floor.tsv:11` correctly records 90. Rebuild the per-demo baseline from that same final JSON. The underlying changes to Calendar, Field and MessageScroller belong to STY-API and are out of scope here.

   ```sh
   node crates/shadcn/verdict/compare.mjs --baseline crates/shadcn/verdict/baseline/mira.tsv target/shadcn-verdict/mira/all/verdict.json --demos=target/shadcn-verdict/mira/all/demos.txt
   ```

   ```text
   LOWER-THAN-BASELINE calendar/CalendarSystems.vue 99.7 -> 0.0
   LOWER-THAN-BASELINE field/FieldSliderDemo.vue 63.6 -> 42.0
   LOWER-THAN-BASELINE message-scroller/MessageScrollerPreviousContextDemo.vue 89.2 -> 64.6
   ```

2. **IMPORTANT · local styling.** A small Mira input-group button leaves 8 px between children. Its extra-small icon variant has 4 px corner radii. The pinned sheet at `style-mira.css:1419–1435` sets a 4 px gap for small and leaves icon-xs at the group's medium radius (8 px in the test theme). `design/mira.rs:385` supplies `button_sm: None`, so `input_group.rs:599,635` preserves the 8 px group gap. At `input_group.rs:637`, icon-xs reads the text-xs button corner. The public button repro resolved the actual style bindings and got `(8.0, Rounded(4.0))` against `(4.0, Rounded(8.0))`. The square sides themselves are correct.

3. **IMPORTANT · residual data and verification.** Two new rows misstate pinned sheet values. `design/residual.tsv:36` makes the Luma and Rhea unchecked fill dark-only. Both sheets at line 59 apply `bg-input/90` in light and dark. At `residual.tsv:79` and `design/lyra.rs:184–187`, Lyra's field title is assigned weight 500. Its sheet at line 623 specifies size and leading and inherits weight. The upstream `FieldTitle` is a div with no weight utility (`bases/radix/ui/field.tsx:110`), so a normal-weight parent yields 400. The native field already reads this role at `field.rs:565`. The discrepancies originate in the registry and preset. The delegated component readers need no change to reproduce them.

   The shape test checks path membership at `design/tests.rs:159–167` and compares some cells for equality at lines 178–186. Changing only Mira's registered small icon side from `size-7` to `size-9` left the actual shape test green. The repro includes the production test source with an in-memory registry substitution. Cover the new rows against the pinned hooks, including scheme qualifiers and inherited values.

## Other checks

- Matched the pinned React checkout at 45bbf9ba. Mira's four control heights, four glyph sizes, four horizontal paddings, gap, focus width and opacity, drawer inset, dialog media side and small switch dimensions agree. All 13 new rows cite the matching hook in all eight sheets.
- Both mounted Mira scenarios passed plain and with `GUI_COLD_CHECK=1`. The default button retained its ID as its height changed from 36 to 28 px. Setup and unmount deltas were zero. Those are the two fields exposed by `component::Stats`. The icon buttons measured 24 px (xs) and 32/32/32/28/28 px (small) in built-preset order.
- Rendered the Vega input-group page with the shared release gallery and compared raw native PNG bytes with `target/sty-shape-final-raw-vega`. All 11 matched. Independently compared the saved four-style input-group verdicts with the committed per-demo floors. All 44 passed, with page scores 97/97/97/95 for Vega/Nova/Maia/Lyra.
- The previously reported dropdown binding increase concerns a STY-API component reader. This review used the saved full Mira run and did not repeat the measurement suite.

## Repro source

The repro produced the same results with cold checking off and on. Removing the row triggered the expected failure. The wrong cell passed. After the build volume remounted, I compiled the final repro against the same Cargo-built libraries with rustc. The temporary integration source has been deleted.

```text
checkbox column 7: dark:bg-input/90
checkbox column 8: dark:bg-input/90
Lyra field title native weight 500, registry xs medium relaxed
test upstream_residuals ... FAILED
assertion `left == right` failed: missing ["parts.input_group.icon_sm_size"], stale []
test removed_row::shape ... FAILED
test changed_cell::shape ... ok
small gap 8, icon-xs Rounded(Corners { top_left: 4.0, top_right: 4.0, bottom_right: 4.0, bottom_left: 4.0 }), icon-sm Rounded(Corners { top_left: 8.0, top_right: 8.0, bottom_right: 8.0, bottom_left: 8.0 })
test button_styles ... FAILED
```

The following temporary integration target exercises the style bindings, compares residuals and runs the actual shape test against a changed cell and a removed row.

```rust
use gui::prelude::*;
use shadcn::design::{Design, LYRA, MAIA, MIRA, NOVA, VEGA};
use shadcn::{ButtonVariant, InputGroupButtonSize, input_group_button};

const BUILT_PRESETS: &[(&str, Design)] = &[("vega", VEGA), ("nova", NOVA), ("maia", MAIA), ("lyra", LYRA), ("mira", MIRA)];

#[test]
fn button_styles() -> Result<(), gui::ScenarioError> {
    let mut scene = gui::Scenario::measuring(|| {
        shadcn::with_design(|d| *d = MIRA, || {
            fn resolved(size: InputGroupButtonSize) -> gui::Style {
                let mut button = input_group_button(ButtonVariant::Ghost, size);
                let (style, bindings) = button.style_and_bindings();
                let mut style = style.clone();
                bindings.unwrap().apply_to(&mut style);
                style
            }
            let sm = resolved(InputGroupButtonSize::Sm);
            let xs = resolved(InputGroupButtonSize::IconXs);
            let md = resolved(InputGroupButtonSize::IconSm);
            println!("small gap {}, icon-xs {:?}, icon-sm {:?}", sm.row_gap, xs.shape, md.shape);
            assert_eq!((sm.row_gap, xs.shape), (4.0, md.shape));
            gui::div().into_element()
        }).into_element()
    }, 160, 64, 1.0)?;
    scene.settle()
}

mod changed_cell {
    const RAW: &str = include_str!("../src/design/residual.tsv");
    const BAD: [u8; RAW.len()] = {
        let mut bytes = *include_bytes!("../src/design/residual.tsv");
        let key = b"parts.input_group.icon_sm_size\t";
        let mut i = 0;
        loop {
            let mut j = 0;
            while j < key.len() && bytes[i+j] == key[j] { j += 1; }
            if j == key.len() { break; }
            i += 1;
        }
        let mut tabs = 0;
        while tabs < 6 {
            if bytes[i] == b'\t' { tabs += 1; }
            i += 1;
        }
        assert!(bytes[i+5] == b'7');
        bytes[i+5] = b'9';
        bytes
    };
    macro_rules! include_str {
        ("residual.tsv") => { match str::from_utf8(&BAD) { Ok(s) => s, Err(_) => panic!() } };
        ($path:literal) => { core::include_str!($path) };
    }
    include!("../src/design/tests.rs");
}

#[test]
fn upstream_residuals() {
    let registry = include_str!("../src/design/residual.tsv");
    let cell = |path: &str, i: usize| registry.lines().find(|l| l.split('\t').next() == Some(path)).unwrap().split('\t').nth(i).unwrap();
    for (i, css) in [(7, include_str!("../../../references/shadcn-ui/apps/v4/registry/styles/style-luma.css")), (8, include_str!("../../../references/shadcn-ui/apps/v4/registry/styles/style-rhea.css"))] {
        assert!(css.lines().nth(58).unwrap().split_whitespace().any(|u| u == "bg-input/90"));
        println!("checkbox column {i}: {}", cell("parts.check.off", i));
    }
    let lyra = include_str!("../../../references/shadcn-ui/apps/v4/registry/styles/style-lyra.css");
    let css = lyra.lines().nth(622).unwrap();
    assert!(!css.contains("font-medium"));
    println!("Lyra field title native weight {}, registry {}", LYRA.parts.field_layout.title.weight, cell("parts.field_layout.title", 5));
    assert_eq!((cell("parts.check.off", 7), cell("parts.check.off", 8), LYRA.parts.field_layout.title.weight), ("bg-input/90", "bg-input/90", 400));
}

mod removed_row {
    const RAW: &[u8] = include_bytes!("../src/design/residual.tsv");
    const fn erase() -> ([u8; RAW.len()], usize) {
        let mut out = [0; RAW.len()];
        let (mut i, mut j) = (0, 0);
        while i < RAW.len() {
            let start = i;
            while i < RAW.len() && RAW[i] != b'\n' { i += 1; }
            if i < RAW.len() { i += 1; }
            let key = b"parts.input_group.icon_sm_size\t";
            let mut k = 0;
            while k < key.len() && start+k < i && RAW[start+k] == key[k] { k += 1; }
            if k < key.len() {
                let mut n = start;
                while n < i { out[j] = RAW[n]; j += 1; n += 1; }
            }
        }
        (out, j)
    }
    const SHORT: ([u8; RAW.len()], usize) = erase();
    macro_rules! include_str {
        ("residual.tsv") => { match str::from_utf8(SHORT.0.split_at(SHORT.1).0) { Ok(s) => s, Err(_) => panic!() } };
        ($path:literal) => { core::include_str!($path) };
    }
    include!("../src/design/tests.rs");
}
```

## Round 2

**PASS.** All three round‑1 repros are fixed. Results agreed plain and with `GUI_COLD_CHECK=1`.

1. **Baseline — FIXED.** All 389 unique page, demo and score triples in `baseline/mira.tsv` exactly matched the single final Mira light JSON (SHA-256 `891d980272436a4e5cb4df8d504ca04c6af035973ec69284da73ca310091bba8`). The full manifest comparison passed. The mean of 94.7473 rounds to the recorded floor of 95.
2. **Input group — FIXED.** The public button repro resolved the mounted small button’s gap to 4 px and all four icon-xs corners to the 8 px group radius.
3. **Registry — FIXED.** Luma and Rhea both record the pinned sheet’s unqualified `bg-input/90`. Lyra records inherited title weight and supplies 400. Changing Mira’s small icon cell from `size-7` to `size-9` made the production shape check reject the mismatch (36 px required, 28 px supplied).

The production decoder checked all 219 residual rows across five built presets (1,095 cells, zero skips), including all 204 paths in the pre-task registry. In the temporary integration repro, changing only Vega’s legacy dialog width cell to `sm:max-w-lg` failed with 512 px required and 448 px supplied.

At pin `45bbf9ba`, `style-vega.css:468` specifies `sm:max-w-md` (28 rem), matching Vega’s 448 px. A fresh dialog-page capture on port 5760 scored 100 for each of the four demos in both modes. All four held their committed floors. These captures show the closed triggers.

## Round 3

**PASS.** The reviewer’s chip repro moved the editor’s right edge from 309 to 313 px when a chip was added and back to 309 px when cleared. It passed plain and cold. The reviewer verified the new residual values against all eight sheets, a custom 37 px inherited trace line height, and the weekday locale tables and overrides.

All 389 Mira rows matched the retained verdict. Sixteen scores rose and 373 held. The mean was 96.0483, with 19 FAIL grades and 97 scores below 99. Issues 386–406 account for the 97 misses. The measurement ledger matched the report across 75 cases and 342 counters.

The reviewer confirmed two Nova trace scores of 99.2 against floors of 100 but initially lacked pre-round evidence. After review, the orchestrator compared both archived reports. Both demo rows matched exactly, including 0.83% differing ink and 112 × 28 px bounds on each side. The [round-three brief](sty-mira-brief.md) records both report hashes.
