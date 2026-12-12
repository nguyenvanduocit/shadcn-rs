# IMA-INTRINSIC r1 Codex review

**FAIL.** Nine IMPORTANT findings reproduced on macOS in both modes. The count fixes for #1111 and #1112 held. The new width path still returns visibly wrong boxes, drops a declared height input and retains the entire resize history.

I reviewed the handoff's merge paths, including the new `intrinsic.rs`, against ADR-0055 §§1 and 4, D416–D421 and the bridge research note. Locations below are relative to `crates/gui/src/layout/engine/` unless otherwise specified. The findings concern the proposed contract. I did not run an older checkout to date each discrepancy.

## IMPORTANT findings

Pairs are [min-content, max-content] in logical pixels. I measured Chrome 145.0.7632.109 with headless Chromium on local HTML, using border-box sizing, zero margins and padding by default, and `offsetWidth` at each keyword. For the [40, 60] content control I used two inline blocks of 20 and 40 with a breakable space at font size zero. The Rust leaf supplies those two widths directly. For findings 1–5 I checked both the pair and the actual width of a keyword-sized child of an 800px block. Both showed the same errors.

1. **Ratio transfer caps the content minimum too early** (`review_ratio`). With height and max-height 30, ratio 2 and a 120px child, both a block and a flex row contribute [60, 60]. Chrome gives [120, 120]. `intrinsic.rs:228–239,286–291,335–347` applies the transferred maximum in `frame.outer` before passing the minimum to `Transfer::settle`. The 120px minimum has already become 60. The horizontal probe from `block.rs:343–345` takes this same path. Preserve the content floor for the measure-side rule in `ratio.rs:459–465`. Research §9.1 L3 explicitly covers this reverse transfer.

2. **An inflexible row item contributes its raw basis** (`review_flex`). `intrinsic.rs:582–585,601–615` substitutes the basis for a contribution when the item cannot grow or shrink. It skips the item's hypothetical border-box size. With `flex:0 0 100px`, width 20 and max-width 30, both widths are 100 instead of 30. With basis 10, width 80 and min-width 50, both are 10 instead of 50. A content-box basis of 30 with 8px padding and 2px border on each side gives 30 instead of 50. Blink compares against the border-box base and substitutes the clamped hypothetical size in `flex_layout_algorithm.cc:2968–3038`.

3. **Flex ignores a child's explicit width keyword** (`review_keyword`). A single item with [40, 60] content and `width:min-content` gives its row and single-line column [40, 60]. Chrome gives [40, 40]. For `width:max-content` Chrome gives [60, 60] and the engine again gives [40, 60]. `intrinsic.rs:240–243,601–630` passes both ends through when the dimension has no numeric resolution. The block path selects the child's keyword at `intrinsic.rs:547–552`. Block and grid controls passed.

4. **Clearance and formatting contexts lose the active float widths** (`review_float`). In a flow root, left floats of 50 and 80 separated by a 20px ordinary block clearing both sides give [80, 130] against Chrome [80, 80]. A 50px left float followed by a 70px flow root gives [70, 70] against [70, 120]. At `intrinsic.rs:544–562`, only floats update the float accumulators. Ordinary children can neither clear them nor contribute alongside them when they establish a new formatting context.

5. **An empty grid loses explicit columns** (`review_grid`). Two fixed tracks of 40 and 50 with a 4px gap give [0, 0] against [94, 94]. The empty iterator satisfies `all` at `intrinsic.rs:371–374`. A grid without a leaf returns zero before the column sizer at `intrinsic.rs:411`. The placement dispatcher at `mod.rs:2816–2849` also treats an empty grid as a leaf.

6. **An indefinite margin basis discards the pixel term of calc** (`review_calc`). A 20px child with `margin-left:calc(10% + 15px)` contributes [20, 20] against Chrome [35, 35]. This uses the real `BoxStyle` calc resolver. `intrinsic.rs:544` passes `None` to `resolve_or_zero`. Taffy 0.15.1 `src/util/resolve.rs:45–53,109–111` then skips the calc callback entirely. Resolve the cyclic percentage term at zero while retaining the constant. The plain percentage control passed.

7. **The viewport adapter bypasses root width keywords** (`review_root_abs`). With [40, 60] content and an 800px viewport, switching the root from min-content to max-content gives [800, 800] for block and [60, 60] for flex and grid. Chrome and all three absolute controls give [40, 60]. At `mod.rs:3027–3042` the root adapter leaves a non-ratio box alone (`ratio.rs:281`). `intrinsic.rs:167–170` accepts the viewport's known width or definite available width before consulting the styled keyword. Recording the post-adapter proposal also makes this error invisible to subtree replay.

8. **A leaf that reads available height receives an indefinite height** (`review_available`). For max-content width with no known height and 20px available height the horizontal answer is 21px, while the same leaf's both-axis answer is 84px. With the generator's `Leaf::Tall("ab cd ef gh")` at heights 20, 80, 20 the horizontal sequence is 21, 21, 21 and the size sequence is 84, 21, 84. `mod.rs:349–356` explicitly permits this read. `intrinsic.rs:244,274,317–325,375–388` takes only known or styled height, then replaces the available limit with MaxContent. This drops the input even on the first miss. A fresh horizontal replay shares the error. Distinguish the declared dependency without adding height keys for ordinary text.

9. **Resize history grows without bound** (`review_wrap_history`). I resized a 100%-height flex row containing a wrapping column from 1 through 256px with no edits. Debug inspection of the child showed 16, 64 and 256 retained width pairs after that many passes. A height-reading leaf exhibited the same growth. `intrinsic.rs:5,305,325,342` linearly searches and appends to a persistent vector. `cache.rs:1215–1218,1489–1495` clears it on invalidation and preserves it across mode switches. A pure resize need not invalidate the child (`mod.rs:2052–2061`). The next novel height scans every previous height. Preserve current-pass answers and bound retention across passes. The repro's 256 is a sample length, not a proposed cache limit.

## Independent checks

- **R2 and R3.** My repro used the generator's 18 seed fixtures, four schedules and unchanged `typed_layout/ima.rs:6–19` bounds. I separately counted distinct executed raw non-horizontal ComputeSize proposals, without using projected keys, and compared with `ima::inspect`. Seed 1 path `/0/0` and seed 1000000 path `/0/0/22/0/0/0` each ran two measures against two allowed, with zero intrinsic origins. No unequal cold replay occurred. All 32 overruns had definite available widths and no intrinsic origins. Per schedule, two columns saw different block limits (#1126), two nodes had the width changes on seed 2000001, and four had height changes on seed 3000000 (#1127). The trace reclassification at `trace.rs:87–101` does not explain those overruns.
- **R5.** All schedules gave 41, 401 and 4,001 requests at 10, 100 and 1,000 siblings. The per-node and marginal slopes were zero. A constant-label typed row and flex column chain at depths 8, 16, 32 and 64 gave 134, 318, 448 and 912 requests. The slopes were −0.01446 and −0.08222. I saw no positive growth on these shapes. This does not settle the separate #1085 chain.
- **Broken variants.** Counting raw axes and run modes on three requests gave one pair and zero placements normally, three pairs under IntrinsicHeight and three placements under IntrinsicLayout. Both break the work invariant. The normal inline and typed controls issued only horizontal child probes. I found no preliminary layout outside the declared wrapping-column exception.
- **Other controls.** Grid auto, min-content, max-content and fit-content(50px) tracks matched [40, 60], [40, 40], [60, 60] and [40, 50]. Row wrap, column wrap, out-of-flow exclusion, a breakable inline object, typed row, column and stack passed. Real text edits toggling a long word and nowrap, and percentage-height ratio edits, matched fresh answers. Repeating the unchanged frame at 16, 64 and 256 resizes made zero calls and zero measured allocations on the calling thread. I relied on the handoff for the 145,006 release misses, full fixture counts and the #1125 release harness. I ran only my filtered repros.

## Reproduction

The reduced tests below failed in both runs, nine out of nine. The temporary file was removed per the brief. Each finding names its test. The same commands with that name in place of `review_` isolate it.

```sh
SHADCN_RS_AGENT=IMA-INTRINSIC cargo test -p gui --test poc_ima_codex review_ -- --nocapture --test-threads=1
SHADCN_RS_AGENT=IMA-INTRINSIC GUI_COLD_CHECK=1 cargo test -p gui --test poc_ima_codex review_ -- --nocapture --test-threads=1
```

<details>
<summary>Reduced crates/gui/tests/poc_ima_codex.rs</summary>

```rust
use gui::layout::engine::{Measure, MeasureReads, Measured, Node, Schedule, trace_ask};
use taffy::{BoxSizing, Clear, Float, LayoutInput, RequestedAxis, RunMode, SizingMode, prelude::*};
type S = taffy::Style<String>;
type N = Node<S, Content>;
#[derive(Debug)]
struct Content;
#[test]
fn review_root_abs() {
    let mut wrong = 0;
    for d in [Display::Block, Display::Flex, Display::Grid] {
        for abs in [false, true] {
            let a = [Dimension::min_content(), Dimension::max_content()].map(|kw| {
                let mut c = boxn(d, vec![N::new(S::default(), Some(Content))]);
                c.style.size.width = kw;
                let mut root = if abs {
                    c.style.position = Position::Absolute;
                    boxn(Display::Block, vec![c])
                } else {
                    c
                };
                root.recount();
                root.trace_questions();
                root.compute_root(
                    Size {
                        width: AvailableSpace::Definite(800.),
                        height: AvailableSpace::Definite(600.),
                    },
                    &mut (),
                    Schedule::default(),
                );
                let n = if abs { &root.children[0] } else { &root };
                n.layout().size.width
            });
            eprintln!("root {d:?} absolute {abs} {a:?}");
            wrong += usize::from(a != [40., 60.]);
        }
    }
    assert_eq!(wrong, 0);
}
#[test]
fn review_calc() {
    use gui::layout::{BoxStyle, Len, engine::calc};
    let mut s = BoxStyle::default();
    s.display = Display::Block;
    let mut root = Node::<BoxStyle, Content>::new(s.clone(), None);
    s.size.width = Len::Px(20.);
    s.margin.left = Len::Calc(calc::intern(calc::CalcSum {
        fraction: 0.1,
        px: 15.,
    }));
    root.children.push(Node::new(s.settled(), None));
    root.recount();
    let a = [AvailableSpace::MinContent, AvailableSpace::MaxContent]
        .map(|w| trace_ask(&mut root, p(w), &mut ()).size.width);
    assert_eq!(a, [35.; 2]);
}
#[test]
fn review_wrap_history() {
    let mut n = boxn(Display::Flex, vec![]);
    n.style.size.height = percent(1.);
    let mut col = boxn(Display::Flex, vec![fixed(20.), fixed(30.)]);
    col.style.flex_direction = FlexDirection::Column;
    col.style.flex_wrap = FlexWrap::Wrap;
    n.children.push(col);
    n.recount();
    for i in 1..=256 {
        let space = Size {
            width: AvailableSpace::Definite(300.),
            height: AvailableSpace::Definite(i as f32),
        };
        n.compute_root(space, &mut (), Schedule::default());
        if [16, 64, 256].contains(&i) {
            let count = format!("{:?}", n.children[0]).matches("Widths {").count();
            eprintln!("wrap resizes {i} cached {count}");
            if i == 256 {
                assert!(count < 256)
            }
        }
    }
}
impl Measure for Content {
    type Cx = ();
    fn reads(&self) -> MeasureReads {
        MeasureReads::TEXT
    }
    fn measure(&self, _: &mut (), known: Size<Option<f32>>, space: Size<AvailableSpace>) -> Measured {
        let w = known.width.unwrap_or(match space.width {
            AvailableSpace::MinContent => 40.,
            AvailableSpace::MaxContent => 60.,
            AvailableSpace::Definite(v) => v.clamp(40., 60.),
        });
        Size {
            width: w,
            height: if w < 60. { 20. } else { 10. },
        }
        .into()
    }
}
fn boxn(display: Display, kids: Vec<N>) -> N {
    let mut n = N::new(
        S {
            display,
            ..S::default()
        },
        None,
    );
    n.children = kids;
    n
}
fn fixed(w: f32) -> N {
    let mut n = boxn(Display::Block, vec![]);
    n.style.size = Size {
        width: length(w),
        height: length(10.),
    };
    n
}
fn p(w: AvailableSpace) -> LayoutInput {
    LayoutInput {
        run_mode: RunMode::ComputeSize,
        axis: RequestedAxis::Horizontal,
        sizing_mode: SizingMode::InherentSize,
        known_dimensions: Size::NONE,
        available_space: Size {
            width: w,
            height: AvailableSpace::MaxContent,
        },
        ..LayoutInput::HIDDEN
    }
}
fn pair(n: &mut N) -> [f32; 2] {
    let mut a = [0.; 2];
    n.question_pass(&mut |n| {
        a = [AvailableSpace::MinContent, AvailableSpace::MaxContent]
            .map(|w| trace_ask(n, p(w), &mut ()).size.width);
    });
    a
}
fn check(name: &str, mut mk: impl FnMut() -> N, expected: [f32; 2]) -> bool {
    let mut n = mk();
    n.recount();
    n.trace_questions();
    let ans = pair(&mut n);
    let placed = [Dimension::min_content(), Dimension::max_content()].map(|kw| {
        let mut c = mk();
        c.style.size.width = kw;
        let mut root = boxn(Display::Block, vec![c]);
        root.recount();
        root.compute_root(
            Size {
                width: AvailableSpace::Definite(800.),
                height: AvailableSpace::Definite(600.),
            },
            &mut (),
            Schedule::default(),
        );
        root.children[0].layout().size.width
    });
    eprintln!("{name} pair {ans:?}, placed {placed:?}, Chrome {expected:?}");
    ans == expected
}
#[test]
fn review_flex() {
    let mut ok = true;
    for (w, b, min, max, ex) in [(20., 100., 0., 30., 30.), (80., 10., 50., 100., 50.)] {
        ok &= check(
            "basis",
            || {
                let mut c = fixed(w);
                c.style.flex_basis = length(b);
                c.style.flex_shrink = 0.;
                c.style.min_size.width = length(min);
                c.style.max_size.width = length(max);
                boxn(Display::Flex, vec![c])
            },
            [ex; 2],
        );
    }
    ok &= check(
        "padding",
        || {
            let mut c = boxn(Display::Block, vec![]);
            c.style.flex_basis = length(30.);
            c.style.flex_shrink = 0.;
            c.style.box_sizing = BoxSizing::ContentBox;
            c.style.padding.left = length(8.);
            c.style.padding.right = length(8.);
            c.style.border.left = length(2.);
            c.style.border.right = length(2.);
            boxn(Display::Flex, vec![c])
        },
        [50.; 2],
    );
    assert!(ok)
}
#[test]
fn review_keyword() {
    let mut ok = true;
    for d in [Display::Block, Display::Flex, Display::Grid] {
        for dir in [FlexDirection::Row, FlexDirection::Column] {
            for (kw, w) in [(Dimension::min_content(), 40.), (Dimension::max_content(), 60.)] {
                ok &= check(
                    &format!("{d:?} {dir:?} {kw:?}"),
                    || {
                        let mut c = N::new(S::default(), Some(Content));
                        c.style.size.width = kw;
                        let mut n = boxn(d, vec![c]);
                        n.style.flex_direction = dir;
                        n
                    },
                    [w; 2],
                )
            }
            if d != Display::Flex {
                break;
            }
        }
    }
    assert!(ok)
}
#[test]
fn review_float() {
    let mut ok = true;
    for clear in [true, false] {
        ok &= check(
            "float",
            || {
                let mut a = fixed(50.);
                a.style.float = Float::Left;
                let mut b = fixed(70.);
                b.style.display = Display::FlowRoot;
                let mut c = fixed(80.);
                c.style.float = Float::Left;
                let mut sep = fixed(20.);
                sep.style.clear = Clear::Both;
                boxn(
                    Display::FlowRoot,
                    if clear { vec![a, sep, c] } else { vec![a, b] },
                )
            },
            if clear { [80.; 2] } else { [70., 120.] },
        );
    }
    assert!(ok)
}
#[test]
fn review_grid() {
    let ok = check(
        "empty grid",
        || {
            let mut g = boxn(Display::Grid, vec![]);
            g.style.grid_template_columns = vec![length(40.), length(50.)];
            g.style.gap.width = length(4.);
            g
        },
        [94.; 2],
    );
    assert!(ok)
}
#[test]
fn review_ratio() {
    let mut ok = true;
    for display in [Display::Block, Display::Flex] {
        ok &= check(
            "reverse",
            || {
                let mut c = boxn(Display::Block, vec![fixed(120.)]);
                c.style.aspect_ratio = Some(2.);
                c.style.size.height = length(30.);
                c.style.max_size.height = length(30.);
                let mut n = boxn(display, vec![c]);
                n.style.align_items = AlignItems::START;
                n
            },
            [120.; 2],
        );
    }
    assert!(ok)
}
#[test]
fn review_available() {
    struct Tall;
    impl Measure for Tall {
        type Cx = ();
        fn measure(&self, _: &mut (), k: Size<Option<f32>>, s: Size<AvailableSpace>) -> Measured {
            let h = k.height.or(s.height.into_option()).unwrap_or(80.);
            Size {
                width: if h <= 20. { 84. } else { 21. },
                height: h,
            }
            .into()
        }
    }
    let mut n = Node::new(S::default(), Some(Tall));
    n.recount();
    let mut a = p(AvailableSpace::MaxContent);
    a.available_space.height = AvailableSpace::Definite(20.);
    let w = trace_ask(&mut n, a, &mut ()).size.width;
    a.axis = RequestedAxis::Both;
    assert_eq!(w, trace_ask(&mut n, a, &mut ()).size.width);
}
```

</details>

FAIL
