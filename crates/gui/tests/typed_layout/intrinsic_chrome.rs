//! Chrome 145.0.7632.109 goldens from review-ima-intrinsic-r1-codex.md.
//! Border-box, 800px viewport. Content models two breakable 20/40px
//! inline blocks with a zero-font-size space. Check probes AND placement.
use gui::layout::engine::{Measure, MeasureReads, Measured, Node, Schedule, trace_ask};
use taffy::{BoxSizing, Clear, Float, LayoutInput, RequestedAxis, RunMode, SizingMode, prelude::*};
type S = taffy::Style<String>;
type N = Node<S, Content>;
#[derive(Debug)]
struct Content;
#[test]
fn review_root_abs() {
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
            assert_eq!(a, [40., 60.], "{d:?}, absolute {abs}");
        }
    }
}
#[test]
fn review_calc() {
    calc_margin(15.);
}
fn calc_margin(px: f32) {
    use gui::layout::{BoxStyle, Len, engine::calc};
    let mut s = BoxStyle::default();
    s.display = Display::Block;
    let mut root = Node::<BoxStyle, Content>::new(s.clone(), None);
    s.size.width = Len::Px(20.);
    s.margin.left = Len::Calc(calc::intern(calc::CalcSum { fraction: 0.1, px }));
    root.children.push(Node::new(s.settled(), None));
    root.recount();
    let a = [AvailableSpace::MinContent, AvailableSpace::MaxContent]
        .map(|w| trace_ask(&mut root, p(w), &mut ()).size.width);
    assert_eq!(a, [20. + px; 2]);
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
    for i in 1..=1000 {
        let space = Size {
            width: AvailableSpace::Definite(300.),
            height: AvailableSpace::Definite(i as f32),
        };
        n.compute_root(space, &mut (), Schedule::default());
        {
            let count = n.children[0].intrinsic_entries();
            assert!(count <= 16, "{i} resizes retained {count}");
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
        a = [AvailableSpace::MinContent, AvailableSpace::MaxContent].map(|w| trace_ask(n, p(w), &mut ()).size.width);
    });
    a
}
/// Class 11. Each endpoint comes from laying out a fresh Taffy tree.
/// No gui adapter, projected key or width algorithm participates.
fn cold_pair(n: &N) -> [f32; 2] {
    fn build(n: &N, tree: &mut taffy::TaffyTree<bool>) -> NodeId {
        if n.children.is_empty() {
            return tree
                .new_leaf_with_context(n.style.clone(), n.leaf.is_some())
                .expect("leaf");
        }
        let ids: Vec<_> = n.children.iter().map(|c| build(c, tree)).collect();
        tree.new_with_children(n.style.clone(), &ids).expect("container")
    }
    [AvailableSpace::MinContent, AvailableSpace::MaxContent].map(|width| {
        let mut tree = taffy::TaffyTree::new();
        tree.disable_rounding();
        let id = build(n, &mut tree);
        tree.compute_layout_with_measure(
            id,
            Size {
                width,
                height: AvailableSpace::MaxContent,
            },
            |input, _, ctx, s| {
                taffy::compute_leaf_layout(
                    input,
                    s,
                    |_, _| 0.,
                    |known, space| {
                        if ctx.is_some_and(|v| *v) {
                            Content.measure(&mut (), known, space).size
                        } else {
                            Size::ZERO
                        }
                    },
                )
            },
        )
        .expect("fresh Taffy layout");
        tree.layout(id).expect("placed").size.width
    })
}

fn check(name: &str, mut mk: impl FnMut() -> N, expected: [f32; 2], taffy: [f32; 2]) {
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
    assert_eq!(cold_pair(&n), taffy, "{name} Taffy control");
    assert_eq!(ans, expected, "{name} Chrome width");
    assert_eq!(placed, expected, "{name} Chrome placement");
}
/// Codex's D437 repro. Inspect both the row and the item it actually
/// placed. A correct width on the parent can hide an overflowing child.
fn inflexible_row(keyword: bool, max: f32, variant: super::TraceVariant) -> ([f32; 2], [f32; 2]) {
    let make = || {
        let mut item = if keyword {
            let mut item = N::new(S::default(), Some(Content));
            item.style.size.width = Dimension::min_content();
            item
        } else {
            let mut item = fixed(20.);
            item.style.flex_basis = length(100.);
            item.style.flex_shrink = 0.;
            item.style.min_size.width = length(0.);
            item.style.max_size.width = length(max);
            item
        };
        item.trace_variant(variant);
        boxn(Display::Flex, vec![item])
    };
    let mut probe = make();
    probe.recount();
    let widths = pair(&mut probe);
    let mut row = make();
    row.style.size.width = Dimension::max_content();
    let mut outer = boxn(Display::Block, vec![row]);
    outer.recount();
    outer.compute_root(
        Size {
            width: AvailableSpace::Definite(800.),
            height: AvailableSpace::Definite(600.),
        },
        &mut (),
        Schedule::default(),
    );
    let row = &outer.children[0];
    (widths, [row.layout().size.width, row.children[0].layout().size.width])
}

#[test]
fn d437_item_construction() {
    use super::TraceVariant::{Normal, StaleRowBasis, UnclampedFlexItem};
    // Chrome 145, flexmin-content and max. Keywords force general
    // flex placement. Only the second case finishes on the row path.
    for variant in [Normal, StaleRowBasis] {
        assert_eq!(inflexible_row(true, 30., variant), ([40.; 2], [40.; 2]));
    }
    assert_eq!(inflexible_row(false, 30., Normal), ([30.; 2], [30.; 2]));
    // Perturb the shared function. Both endpoints and the actual item
    // must move, even on builds where the function is inlined.
    assert_eq!(inflexible_row(false, 30., UnclampedFlexItem), ([100.; 2], [100.; 2]));
}

#[test]
fn intrinsic_generator_rejects_a_stale_row_fraction() {
    for (width, basis) in [(20., 60.), (60., 20.)] {
        let make = || {
            let mut c = fixed(width);
            c.style.flex_basis = length(basis);
            c.style.flex_grow = 2.;
            c.style.flex_shrink = 2.;
            c.style.min_size.width = length(0.);
            boxn(Display::Flex, vec![c])
        };
        let expected = cold_pair(&make());
        let widths = |variant| {
            [AvailableSpace::MinContent, AvailableSpace::MaxContent].map(|w| {
                let mut n = make();
                n.recount();
                n.trace_variant(variant);
                let input = LayoutInput {
                    run_mode: RunMode::PerformLayout,
                    axis: RequestedAxis::Both,
                    ..p(w)
                };
                n.trace_algorithm(input, &mut ()).size.width
            })
        };
        assert_eq!(widths(super::TraceVariant::Normal), expected);
        assert_ne!(widths(super::TraceVariant::StaleRowFraction), expected);
    }
}

#[test]
fn intrinsic_generator_rejects_a_stale_row_basis() {
    use super::TraceVariant::{Normal, StaleRowBasis};
    // Vary the Chrome max control between the 20px preferred size
    // and the 100px inflexible basis. The stale copy affects only the
    // item placed by row::compute, leaving the parent golden intact.
    for max in std::iter::once(30.).chain((1..=32).map(|seed| 21. + super::Rng(seed).below(79) as f32)) {
        let golden = ([max; 2], [max; 2]);
        assert_eq!(inflexible_row(false, max, Normal), golden);
        let broken = inflexible_row(false, max, StaleRowBasis);
        assert_ne!(broken, golden);
        assert_eq!(broken, ([max; 2], [max, 100.]));
    }
}

#[test]
fn review_flex() {
    for (w, b, min, max, ex) in [(20., 100., 0., 30., 30.), (80., 10., 50., 100., 50.)] {
        check(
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
            [f32::max(b, w); 2],
        );
    }
    check(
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
        [50.; 2],
    );
}
#[test]
fn review_keyword() {
    for d in [Display::Block, Display::Flex, Display::Grid] {
        for dir in [FlexDirection::Row, FlexDirection::Column] {
            for (kw, w) in [(Dimension::min_content(), 40.), (Dimension::max_content(), 60.)] {
                check(
                    &format!("{d:?} {dir:?} {kw:?}"),
                    || {
                        let mut c = N::new(S::default(), Some(Content));
                        c.style.size.width = kw;
                        let mut n = boxn(d, vec![c]);
                        n.style.flex_direction = dir;
                        n
                    },
                    [w; 2],
                    if d == Display::Flex && dir == FlexDirection::Row && kw == Dimension::max_content() {
                        [40., 60.]
                    } else {
                        [w; 2]
                    },
                )
            }
            if d != Display::Flex {
                break;
            }
        }
    }
}
#[test]
fn review_float() {
    for clear in [true, false] {
        check(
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
                boxn(Display::FlowRoot, if clear { vec![a, sep, c] } else { vec![a, b] })
            },
            if clear { [80.; 2] } else { [70., 120.] },
            if clear { [80., 130.] } else { [70.; 2] },
        );
    }
}
#[test]
fn review_grid() {
    check(
        "empty grid",
        || {
            let mut g = boxn(Display::Grid, vec![]);
            g.style.grid_template_columns = vec![length(40.), length(50.)];
            g.style.gap.width = length(4.);
            g
        },
        [94.; 2],
        [0.; 2],
    );
}
#[test]
fn review_ratio() {
    for display in [Display::Block, Display::Flex] {
        check(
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
            [60.; 2],
        );
    }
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
#[test]
fn review_auto_margin() {
    check(
        "auto margin",
        || {
            let mut c = boxn(Display::Block, vec![]);
            c.style.aspect_ratio = Some(1.);
            c.style.margin.top = auto();
            let mut row = boxn(Display::Flex, vec![c]);
            row.style.size.height = length(100.);
            row
        },
        [0.; 2],
        [0.; 2],
    );
}
#[test]
fn review_basis_content_box() {
    check(
        "basis 50",
        || {
            let mut c = boxn(Display::Block, vec![]);
            c.style.box_sizing = BoxSizing::ContentBox;
            c.style.padding.left = length(10.);
            c.style.padding.right = length(10.);
            c.style.flex_basis = length(50.);
            c.style.flex_shrink = 0.;
            boxn(Display::Flex, vec![c])
        },
        [70.; 2],
        [70.; 2],
    );
}
#[test]
fn review_text_keyword() {
    for (dir, kw, space, width) in [
        (
            FlexDirection::Row,
            Dimension::min_content(),
            AvailableSpace::MaxContent,
            21.,
        ),
        (
            FlexDirection::Column,
            Dimension::max_content(),
            AvailableSpace::MinContent,
            77.,
        ),
    ] {
        let mut child = super::text("abc def ghi");
        child.style.size.width = kw;
        let mut root = super::css_box(
            S {
                flex_direction: dir,
                ..S::default()
            },
            vec![child],
        );
        root.recount();
        assert_eq!(
            trace_ask(&mut root, p(space), &mut super::Count::default()).size.width,
            width
        );
    }
}
#[test]
fn review_tall() {
    let mut leaf = super::N::new(S::default(), Some(super::Leaf::Tall("ab cd ef gh".to_owned())));
    leaf.recount();
    let mut cx = super::Count::default();
    let widths = [20., 80., 20.].map(|h| {
        let mut a = p(AvailableSpace::MaxContent);
        a.available_space.height = AvailableSpace::Definite(h);
        let w = trace_ask(&mut leaf, a, &mut cx).size.width;
        a.axis = RequestedAxis::Both;
        [w, trace_ask(&mut leaf, a, &mut cx).size.width]
    });
    assert_eq!(widths, [[84.; 2], [21.; 2], [84.; 2]]);
}

#[test]
fn intrinsic_automatic_minimum_uses_content_for_a_definite_basis() {
    for preferred in [Dimension::max_content(), length(80.)] {
        check(
            "automatic minimum",
            || {
                let mut item = N::new(S::default(), Some(Content));
                item.style.size.width = preferred;
                item.style.flex_basis = length(10.);
                item.style.flex_shrink = 0.;
                boxn(Display::Flex, vec![item])
            },
            [40.; 2],
            if preferred == Dimension::max_content() {
                [40.; 2]
            } else {
                [80.; 2]
            },
        );
    }
}

#[test]
fn intrinsic_height_dependent_contribution_and_width_do_the_work_once() {
    let (desc, space) = super::seeded(3);
    let mut n = super::build(&desc);
    n.recount();
    n.trace_questions();
    n.compute_root(space, &mut super::Count::default(), Schedule::default());
    let leaf = &n.children[10].children[3].children[1];
    let runs = leaf
        .questions()
        .iter()
        .filter(|q| q.ran && q.raw.axis == RequestedAxis::Horizontal)
        .count();
    assert_eq!(runs, 1);
}

fn generated_pairs(variant: super::TraceVariant) -> usize {
    let mut errors = 0;
    for seed in 1..=64 {
        let mut rng = super::Rng(seed);
        let px = 1. + rng.below(20) as f32;
        let kw = rng.pick(&[Dimension::max_content(), Dimension::min_content()]);
        let mut item = N::new(S::default(), Some(Content));
        item.style.size.width = kw;
        let mut column = boxn(Display::Flex, vec![item]);
        column.style.flex_direction = FlexDirection::Column;
        column.children[0].trace_variant(variant);
        let mut padded = boxn(Display::Block, vec![]);
        padded.style.box_sizing = BoxSizing::ContentBox;
        padded.style.padding.left = length(px);
        padded.style.flex_basis = length(30.);
        padded.style.flex_shrink = 0.;
        let mut auto_margin = boxn(Display::Block, vec![]);
        auto_margin.style.aspect_ratio = Some(1.);
        if rng.below(2) == 0 {
            auto_margin.style.margin.top = auto()
        } else {
            auto_margin.style.margin.bottom = auto()
        }
        let mut row = boxn(Display::Flex, vec![auto_margin]);
        row.style.size.height = length(px);
        for mut n in [column, boxn(Display::Flex, vec![padded]), row] {
            n.recount();
            let cold = cold_pair(&n);
            errors += usize::from(pair(&mut n) != cold);
        }

        // For the cases on which Taffy disagrees, vary the dimensions
        // in the Chrome clear, tracks, calc and root controls.
        let mut g = boxn(Display::Grid, vec![]);
        g.style.grid_template_columns = vec![length(px), length(50.)];
        g.style.gap.width = length(4.);
        g.recount();
        assert_eq!(pair(&mut g), [px + 54.; 2]);
        let mut first = fixed(px);
        let mut last = fixed(80.);
        first.style.float = Float::Left;
        last.style.float = Float::Left;
        let mut separator = fixed(20.);
        separator.style.clear = Clear::Both;
        let mut flow = boxn(Display::FlowRoot, vec![first, separator, last]);
        flow.recount();
        assert_eq!(pair(&mut flow), [80.; 2]);
        calc_margin(px);
        let mut root = boxn(
            rng.pick(&[Display::Block, Display::Grid, Display::Flex]),
            vec![N::new(S::default(), Some(Content))],
        );
        root.style.size.width = kw;
        root.recount();
        root.compute_root(
            Size {
                width: AvailableSpace::Definite(80. + px),
                height: AvailableSpace::MaxContent,
            },
            &mut (),
            rng.pick(&super::FOUR),
        );
        assert_eq!(
            root.layout().size.width,
            if kw == Dimension::min_content() { 40. } else { 60. }
        );
    }
    errors
}

#[test]
fn intrinsic_generator_checks_fresh_layout_and_detects_a_stale_keyword_rule() {
    assert_eq!(generated_pairs(super::TraceVariant::Normal), 0);
    assert!(generated_pairs(super::TraceVariant::StaleKeyword) > 0);
}

#[test]
fn intrinsic_resize_history_respects_active_height_queries() {
    let mut row = super::css_box(
        S::default(),
        vec![super::N::new(
            S::default(),
            Some(super::Leaf::Tall("ab cd ef gh".into())),
        )],
    );
    row.recount();
    let mut cx = super::Count::default();
    let input = |height| {
        let mut q = p(AvailableSpace::MaxContent);
        q.known_dimensions.height = Some(height);
        q.available_space.height = AvailableSpace::Definite(height);
        q
    };
    row.question_pass(&mut |n| {
        for h in 1..=20 {
            assert_eq!(trace_ask(n, input(h as f32), &mut cx).size.width, 84.);
        }
        assert_eq!(n.intrinsic_entries(), 20);
        let calls = cx.0;
        trace_ask(n, input(1.), &mut cx);
        assert_eq!(cx.0, calls, "evicted an active proposal");
    });
    for h in 21..=1020 {
        row.question_pass(&mut |n| {
            let width = trace_ask(n, input(h as f32), &mut cx).size.width;
            assert_eq!(
                width,
                if h >= 80 {
                    21.
                } else if h >= 40 {
                    42.
                } else {
                    84.
                }
            );
            assert!((1..=16).contains(&n.intrinsic_entries()), "height {h}");
            assert_eq!(n.children[0].intrinsic_entries(), 0);
        });
    }
}

#[test]
fn intrinsic_table_body_does_not_repeat_an_indefinite_probe() {
    let grid = super::fr_grid(vec![
        super::flex_row(vec![super::text("hello")]),
        super::flex_row(vec![super::text("foo bar")]),
    ]);
    let body = super::flex_column(vec![grid]);
    let mut table = super::flex_column(vec![body]);
    table.style.size.width = length(1200.);
    let mut root = super::flex_column(vec![table]);
    root.style.overflow = taffy::Point {
        x: taffy::Overflow::Scroll,
        y: taffy::Overflow::Scroll,
    };
    root.recount();
    root.trace_questions();
    root.compute_root(
        Size {
            width: AvailableSpace::Definite(1200.),
            height: AvailableSpace::Definite(800.),
        },
        &mut super::Count::default(),
        Schedule::default(),
    );
    let table = &root.children[0];
    let body = &table.children[0];
    for n in [table, body] {
        let probes = n
            .questions()
            .iter()
            .filter(|q| q.ran && q.raw.run_mode == RunMode::ComputeSize && q.raw.axis == RequestedAxis::Vertical)
            .count();
        assert_eq!(probes, 1, "the basis and automatic minimum used the same height");
    }
}

#[test]
fn intrinsic_column_keeps_distinct_block_limits_when_an_item_reads_them() {
    struct Different;
    impl Measure for Different {
        type Cx = ();
        fn measure(&self, _: &mut (), known: Size<Option<f32>>, space: Size<AvailableSpace>) -> Measured {
            Size {
                width: known.width.unwrap_or(60.),
                height: if space.height == AvailableSpace::MinContent {
                    10.
                } else {
                    40.
                },
            }
            .into()
        }
    }
    let mut col = Node::new(
        S {
            flex_direction: FlexDirection::Column,
            ..S::default()
        },
        None,
    );
    col.children.push(Node::new(S::default(), Some(Different)));
    col.recount();
    let mut q = p(AvailableSpace::Definite(80.));
    q.known_dimensions.width = Some(80.);
    q.axis = RequestedAxis::Vertical;
    let widths = [
        AvailableSpace::MaxContent,
        AvailableSpace::MinContent,
        AvailableSpace::Definite(80.),
    ];
    let actual = widths.map(|h| {
        q.available_space.height = h;
        trace_ask(&mut col, q, &mut ()).size.height
    });
    assert_eq!(actual, [40., 10., 40.]);
}

#[test]
fn keys_column_main_size_uses_the_flex_basis() {
    // Chromium 145, columnBasis in intrinsic_chrome.html. A flexible
    // item with a 30px basis and 100px preferred height takes 30px.
    for grow in [0., 1.] {
        for space in [
            AvailableSpace::MaxContent,
            AvailableSpace::MinContent,
            AvailableSpace::Definite(600.),
        ] {
            let mut item = fixed(20.);
            item.style.size.height = length(100.);
            item.style.min_size.height = length(0.);
            item.style.flex_basis = length(30.);
            item.style.flex_grow = grow;
            let mut col = boxn(Display::Flex, vec![item]);
            col.style.flex_direction = FlexDirection::Column;
            col.recount();
            let mut q = p(AvailableSpace::Definite(80.));
            q.known_dimensions.width = Some(80.);
            q.available_space.height = space;
            q.axis = RequestedAxis::Both;
            q.run_mode = RunMode::PerformLayout;
            assert_eq!(
                trace_ask(&mut col, q, &mut ()).size.height,
                30.,
                "{space:?} grow {grow}"
            );
        }
    }
}
