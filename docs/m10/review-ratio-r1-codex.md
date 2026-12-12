# RATIO r1 · Codex review

**FAIL.** A redundant `max-width:60px` on a 60px ratio box can cut an absolute box or its enclosing flex line from 75px to 30px. The same limit can change the percentage basis in a wrapping row. The shared scalar conversion works, but several callers still treat a transferred limit as a hard constraint on the settled box.

I reviewed the handoff paths, including the untracked module and both fixtures, against D425, D426, §9, ADR-0055 §2 and class 58. The results below use macOS and standards-mode Chrome 145. Every IMPORTANT result reproduced plain and with `GUI_COLD_CHECK=1`. The commands and complete reduced tests are below. Engine file references are relative to `crates/gui/src/layout/engine/`.

## IMPORTANT 1 · Transferred limits override the content minimum or an imposed size

Repro `chrome`, cases below. Unless stated otherwise, the parent is 400px wide, the box is a 60px-wide block with ratio 2 and automatic minimum, and its children have heights 50% and 60px. All sizes are border-box px.

| Case | Input | Engine | Chrome 145 | Path |
| --- | --- | --- | --- | --- |
| `absolute` | Add max-width 60, position absolute at top left in a 100px-high parent | 60 × 30 | 60 × 75 | `ratio.rs:443–459` publishes a transferred max-height 30 to Taffy. `references/taffy/src/compute/oof.rs:694–708,746–748` clamps and stores that height even when content needs 75. |
| `reverse` | Auto width, height and max-height 30, both children 120px wide | 60 × 30 | 120 × 30 | `ratio.rs:396–415` asks for min-content width. `block.rs:462–469,519–525` clamps the probe to the transferred 60 before settlement. Removing max-height restores 120. |
| `inner_row` | Add max-width 60 and make the box a flex row | 60 × 30 | 60 × 60 | `flex.rs:682–698,2123–2129` clamps the settled cross size again using the transferred maximum. |
| `column` | Parent and box both flex columns, auto box width, max-height 20 | 40 × 20 | 400 × 20 | The same cross-size clamp overrides the width imposed by the stretching parent. |
| `line` | Parent is a flex row, add max-width 60 to the item | Parent 30 high, item 75 | Both 75 high | `flex.rs:1651–1652,1725–1733,1858–1870` reduces the measured contribution to 30 before sizing the line. |
| `wrap` | Same item in a wrapping row 75px high | First child 37.5 | First child 15 | `flex.rs:2375–2394` compares target 75 to the clipped hypothetical 30, mistakes natural height for imposed stretch and passes 75 as definite. This reopens #1108 under a source-axis maximum. |

The shared contract needs to distinguish limits that constrain a tentative transfer from the box's own constraints on the final result. The matrix should include a source maximum equal to the source size in both directions, with content that exceeds the transfer.

## IMPORTANT 2 · Percentage limits disappear before grid and absolute stretch

Repro `chrome`, `grid_pct` and `inset_pct`. In a 400 × 100 parent, use auto width, ratio 2 and max-height 20%. The implicit grid item is **400 × 40 vs Chrome 80 × 40**. The absolutely positioned item with left, right and top zero is **400 × 20 vs Chrome 40 × 20**.

`mod.rs:3316–3326,3415–3427` supplies `Untransferred`. Its `limits` at `ratio.rs:439–455` accepts only literal px. Taffy later resolves the percentage with a real area but has no ratio to constrain the stretched width. `ratio.rs:263–275` keeps the imposed width. The implicit grid's row grows to 200, so its 20% limit differs from the absolute case.

## IMPORTANT 3 · A measured height replaces the initial percentage basis

Repro `chrome`, `pct` and `fit`.

- In an auto-height flex row, set the ratio item's height to 50%. The unresolved percentage leaves the item 60 × 30 in both engines. Its 50% child gets **0 vs Chrome 15**. `flex.rs:1701–1708` lets the measurement use the ratio. `flex.rs:2380–2394` reopens only a syntactic auto height, and `flex.rs:1240–1245` marks the returned height indefinite. `ratio.rs:117–130` then drops the basis.
- In the absolute case from finding 2 remove the right inset. The fit-content width is zero and the box is 0 × 20 in both engines. The first child gets **10 vs Chrome 0**. With auto width and no inline stretch, `ratio.rs:519–524,267–275` retains both dimensions returned for placement. `initial_block_size` at `ratio.rs:132–138` uses the final 20 in place of the initial zero.

## IMPORTANT 4 · Auto-width flex and grid roots miss their source width

Repro `chrome`, `root_flex` and `root_grid`. At 800 × 600, use auto width, max-width 60 and ratio 2. The flex column root is **0 × 30 vs Chrome 60 × 75**, with first child **0 vs 15**. The grid root is **0 × 60 vs Chrome 60 × 60**. The root adapter at `mod.rs:3014–3016` runs only for `Display::Block`. Taffy's viewport stretch also requires `is_block()` (`references/taffy/src/compute/mod.rs:214,246–255`). Both axes reach `ratio.rs:303–313` open, so neither root gets a transfer. The matrix's fixed-width roots hide this.

## IMPORTANT 5 · The D426 scan accepts a method alias and inverse transfer

Repro `ownership`. `tools/check.sh:205–213` requires a following parenthesis on a method name or a literal operand named `ratio` or `aspect_ratio`. The compiled test binds `<S as taffy::CoreStyle>::aspect_ratio` to `read`, reads `ar` and computes `60. * ar.recip()`. It returns 30 and the scan exits **0**. The direct-call control exits **1**. The test supplies the source to the actual scan in memory. No engine file was modified. I found no existing out-of-module scalar transfer in this diff. The guard should reject method references as well as calls, before the scalar can be renamed or passed through another calculation.

## Independent checks

- `SHADCN_RS_AGENT=RATIO node crates/shadcn/verdict/layout.mjs engine/ratio_matrix --stdout | cmp - crates/gui/tests/chrome_layout/engine/ratio_matrix.chrome` matched byte for byte. I separately rendered 1,104 combinations across 12 placements, four inner displays and 23 style variants. This included content-box and border-box with 6px padding and 2px borders. The table and repro use selected failures from those comparisons.
- The explicit-zero control gave 30px against `ratio_matrix.chrome:20`. Treating that minimum as auto produced 75px against the same golden. This is a test-input substitution. I relied on the handoff for the full source mutation count because review is read-only. The provisional-placement switch with uncached children produced two “2 layouts (1 allowed)” faults. The direct style read failed the scan as expected.
- Seed 58, 512 edits per schedule across four schedules, toggled the ratio, limits and parent and child contexts. Retained layouts matched fresh trees at every step. No ordinary pass faults appeared. The additional typed row, column and stack probes used single-definite-axis leaves per ADR-0027. All 18 sizes agreed. The unchanged second pass allocated zero on the calling thread across the 1,104 CSS trees.
- `SHADCN_RS_AGENT=RATIO cargo run -q --release --locked -p gui --example layout_bench -- 5000 measure` reported 170,007 misses and 60,000 leaf measures on both schedules. Forge reported an LLVM fallback for gui during test builds.

## Reproduction

The review brief requires removal of temporary tests. The two failing tests below reproduce all five findings as `crates/gui/tests/poc_ratio_r1_codex.rs`. The `chrome` tuples contain width, height and first child height. The `line` case reads the parent height.

```sh
SHADCN_RS_AGENT=RATIO cargo test -q --locked -p gui --test poc_ratio_r1_codex -- --nocapture --test-threads=1
GUI_COLD_CHECK=1 SHADCN_RS_AGENT=RATIO cargo test -q --locked -p gui --test poc_ratio_r1_codex -- --nocapture --test-threads=1
```

<details>
<summary>Reduced Rust repros</summary>

```rust
use gui::layout::engine::{Measure,Measured,Node,Schedule,check_passes};
use taffy::prelude::*;
type S = taffy::Style<String>;
type N = Node<S, Empty>;
#[derive(Debug, Clone, PartialEq)]
struct Empty;
impl Measure for Empty {
    type Cx = ();
    fn measure(&self, _: &mut (), _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured {
        Size::ZERO.into()
    }
}
fn block() -> S { S {display: Display::Block, position: Position::Relative, ..S::default()} }
#[test]
fn chrome() {
    let mut bad = Vec::new();
    for (case,want) in [
        ("absolute",[60.,75.,15.]), ("reverse",[120.,30.,15.]),
        ("inner_row",[60.,60.,15.]), ("line",[60.,75.,15.]),
        ("wrap",[60.,75.,15.]), ("column",[400.,20.,2.859375]),
        ("grid_pct",[80.,40.,20.]), ("inset_pct",[40.,20.,10.]),
        ("pct",[60.,30.,15.]), ("fit",[0.,20.,0.]),
        ("root_flex",[60.,75.,15.]), ("root_grid",[60.,60.,0.])
    ] {
        let mut p = block();
        p.size.width = length(400.);
        let mut s = block();
        s.size.width = length(60.);
        s.aspect_ratio = Some(2.);
        if matches!(case,"absolute"|"line"|"wrap"|"inner_row"|"root_flex"|"root_grid") {
            s.max_size.width = length(60.);
        }
        if matches!(case,"absolute"|"fit"|"inset_pct"|"grid_pct") {
            p.size.height = length(100.);
            if case=="grid_pct" {p.display=Display::Grid;} else {
                s.position=Position::Absolute; s.inset.top=length(0.); s.inset.left=length(0.);
            }
            if case=="inset_pct" {s.inset.right=length(0.);}
            if case!="absolute" {s.size.width=auto(); s.max_size.height=percent(0.2);}
        }
        if matches!(case,"line"|"wrap"|"pct"|"column") {p.display=Display::Flex;}
        if case=="wrap" {p.size.height=length(75.); p.flex_wrap=FlexWrap::Wrap;}
        if case=="pct" {s.size.height=percent(0.5);}
        if case=="reverse" {s.size.width=auto(); s.size.height=length(30.); s.max_size.height=length(30.);}
        if case=="inner_row" {s.display=Display::Flex;}
        if case=="column" || case.starts_with("root") {
            s.size.width=auto(); s.display=Display::Flex; s.flex_direction=FlexDirection::Column;
            if case=="column" {p.flex_direction=FlexDirection::Column; s.max_size.height=length(20.);}
            if case=="root_grid" {s.display=Display::Grid;}
        }
        let mut b=N::new(s,None);
        for height in [percent(0.5),length(60.)] {
            let mut kid=block(); kid.size.height=height;
            if case=="reverse" {kid.size.width=length(120.);}
            b.children.push(N::new(kid,None));
        }
        let mut n=if case.starts_with("root") {b} else {
            let mut n=N::new(p,None); n.children.push(b); n
        };
        n.recount();
        n.compute_root(Size {width:AvailableSpace::Definite(800.),height:AvailableSpace::Definite(600.)},
                       &mut (),Schedule::default());
        assert!(check_passes(&n).is_empty());
        let b=if case.starts_with("root") {&n} else {&n.children[0]};
        let h=if case=="line" {n.layout().size.height} else {b.layout().size.height};
        let got=[b.layout().size.width,h,b.children[0].layout().size.height];
        if got.iter().zip(want).any(|(x,y)| (x-y).abs()>0.017) {bad.push((case,got,want));}
    }
    assert!(bad.is_empty(),"{bad:?}");
}
#[test]
fn ownership() {
    let read = <S as taffy::CoreStyle>::aspect_ratio;
    let s = S {aspect_ratio:Some(2.), ..block()};
    let ar = read(&s).unwrap();
    assert_eq!(60. * ar.recip(), 30.);
    let script = include_str!("../../../tools/check.sh").split("# D426.").nth(1).unwrap();
    let scan = script.split_once("import re\n").unwrap().1.split_once("\nPY\n").unwrap().0;
    for source in ["style.aspect_ratio()",include_str!("poc_ratio_r1_codex.rs").split("fn ownership()").nth(1).unwrap().split("let script").next().unwrap()] {
        let py=format!("import re, pathlib\npathlib.Path.rglob=lambda p,g:[p/'stack.rs']\npathlib.Path.read_text=lambda self: {source:?}\n{scan}");
        let status=std::process::Command::new("python3").args(["-c",&py]).status().unwrap();
        assert_eq!(status.code(),Some(1),"{source}");
    }
}
```
</details>

FAIL
