//! Pending edits and proposal order in a single retained pass.
use super::*;
use gui::layout::engine::{Bound, Passes};
use taffy::{LayoutInput, RunMode, SizingMode};

#[derive(Clone, Copy)]
enum Label {
    Word(f32),
    Wrap,
    Midline,
}

impl Measure for Label {
    type Cx = Count;

    fn reads(&self) -> MeasureReads {
        match self {
            Self::Midline => MeasureReads {
                available_height: true,
                width_reads_height: false,
                baseline_reads_height: true,
                centred: false,
                width_alone: false,
            },
            _ => MeasureReads::TEXT,
        }
    }

    fn measure(&self, _: &mut Count, known: Size<Option<f32>>, av: Size<AvailableSpace>) -> Measured {
        let (width, height, first, last) = match self {
            Self::Word(w) => (*w, 8., 4., 4.),
            Self::Wrap => {
                let wrap = matches!(known.width.map_or(av.width, AvailableSpace::Definite),
                    AvailableSpace::Definite(w) if w < 70.);
                if wrap { (35., 16., 5., 13.) } else { (70., 8., 5., 5.) }
            }
            Self::Midline => {
                let h = match av.height {
                    AvailableSpace::Definite(h) => h,
                    _ => 8.,
                };
                (8., h, h / 2., h / 2.)
            }
        };
        Measured {
            size: Size { width, height },
            baselines: taffy::Baselines {
                first: Some(first),
                last: Some(last),
            },
        }
    }
}

type Tree = Node<Style, Label>;

fn label(x: Label) -> Tree {
    Tree::new(Style::default(), Some(x))
}

fn at(height: f32) -> LayoutInput {
    let mut p = probe(80., height);
    p.known_dimensions.height = Some(height);
    p
}

fn siblings(hug: f32, fill: f32) -> Tree {
    let mut root = Tree::row(
        Style {
            size: Size {
                width: length(100.),
                height: length(20.),
            },
            ..Style::default()
        },
        |r| {
            r.hug(label(Label::Word(hug)));
            r.fill(1., label(Label::Word(fill)));
        },
    );
    root.recount();
    root
}

#[test]
fn pending_siblings_use_the_final_proposal_once() {
    let mut rng = Rng(1084);
    for step in 0..24 {
        let after = if step == 0 {
            [40., 25.]
        } else {
            [rng.pick(&[10., 20., 25., 55.]), rng.pick(&[3., 11., 27.])]
        };
        for schedule in FOUR {
            let mut live = siblings(20., 15.);
            live.trace_questions();
            live.compute_root(Size::MAX_CONTENT, &mut Count::default(), schedule);
            for i in if step % 2 == 0 { [0, 1] } else { [1, 0] } {
                let child = &mut live.children[i];
                child.leaf = Some(Label::Word(after[i]));
                let change = child.settle(false, true, Change::None);
                live.settle_child(i, change);
            }
            live.compute_root(Size::MAX_CONTENT, &mut Count::default(), schedule);
            let mut cold = siblings(after[0], after[1]);
            cold.compute_root(Size::MAX_CONTENT, &mut Count::default(), SEQUENTIAL);
            assert_eq!(live.children[1].layout().size.width, 100. - after[0]);
            for (child, rebuilt) in live.children.iter().zip(&cold.children) {
                assert_eq!(child.layout(), rebuilt.layout());
            }
            assert_eq!(check_passes(&live), Vec::<String>::new(), "step {step} {schedule:?}");
        }
    }
}

fn positioned(left: f32, content: &str, direction: FlexDirection) -> N {
    let mut icon = sized(5., 5.);
    icon.style.position = Position::Absolute;
    icon.style.inset.left = length(left);
    icon.style.inset.top = length(2.);
    let row = css_box(
        Style {
            position: Position::Static,
            flex_direction: direction,
            ..Style::default()
        },
        vec![text(content), icon],
    );
    css_box(
        Style {
            position: Position::Relative,
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
        vec![row],
    )
}

// Classes 42 and 57. A matching flex size cannot certify an absolute inset.
#[test]
fn pending_inset_and_equal_width_text_share_a_frame() {
    let mut rng = Rng(57);
    for step in 0..24 {
        let left = if step == 0 { 30. } else { rng.pick(&[5., 22., 38.]) };
        let direction = if step == 0 {
            FlexDirection::Row
        } else {
            rng.pick(&[FlexDirection::Row, FlexDirection::Column])
        };
        for schedule in FOUR {
            let mut live = positioned(10., "aaaa", direction);
            live.compute_root(Size::MAX_CONTENT, &mut Count::default(), schedule);
            for i in if step % 2 == 0 { [1, 0] } else { [0, 1] } {
                let row = &mut live.children[0];
                let child = &mut row.children[i];
                if i == 1 {
                    child.style.inset.left = length(left);
                } else {
                    child.leaf = Some(Leaf::Text("bbbb".into()));
                }
                let change = child.settle(i == 1, i == 0, Change::None);
                let change = row.settle_child(i, change);
                live.settle_child(0, change);
            }
            live.compute_root(Size::MAX_CONTENT, &mut Count::default(), schedule);
            let mut cold = positioned(left, "bbbb", direction);
            cold.compute_root(Size::MAX_CONTENT, &mut Count::default(), SEQUENTIAL);
            assert_eq!(cold.children[0].children[1].layout().location.x, left);
            assert_eq!(engine_boxes(&live), engine_boxes(&cold), "step {step} {schedule:?}");
            assert_eq!(overflow_geometry(&live), overflow_geometry(&cold));
            assert_eq!(check_passes(&live), Vec::<String>::new());
        }
    }
}

#[test]
fn padded_text_uses_content_width_in_either_order() {
    use gui::layout::{BoxStyle, Leaf};
    let make = || {
        let mut s = BoxStyle::default();
        s.padding.left = 30.;
        Node::new(
            s,
            Some(
                Leaf::Text {
                    width_rounds_up: false,
                    content: "test test".into(),
                    text: gui::style::ResolvedText::root(gui::Color::BLACK),
                    runs: Default::default(),
                    objects: vec![],
                }
                .measuring(),
            ),
        )
    };
    let mut p = probe(80., 40.);
    p.available_space.height = AvailableSpace::MaxContent;
    let place = LayoutInput {
        run_mode: RunMode::PerformLayout,
        ..p
    };
    for asks in [[place, p], [p, place]] {
        let mut live = make();
        live.recount();
        live.trace_questions();
        let mut ts = gui::text::TextSystem::new();
        live.question_pass(&mut |n| {
            let actual = asks.map(|q| trace_ask(n, q, &mut ts));
            let cold = cold_answer(&mut make(), p, true, &mut gui::text::TextSystem::new());
            for out in actual {
                assert_eq!((out.size, out.baselines), (cold.size, cold.baselines));
            }
            assert_eq!(cold.size.height, 48.);
            assert_eq!((cold.baselines.first, cold.baselines.last), (Some(18.), Some(42.)));
            if asks[0].run_mode == RunMode::PerformLayout {
                assert!(!n.questions()[1].ran);
            }
        });
    }
}

#[test]
fn padded_wrap_preserves_last_line_at_fixed_height() {
    let mut rng = Rng(35);
    for step in 0..32 {
        let padding = if step == 0 {
            20.
        } else {
            rng.pick(&[0., 8., 10., 11., 20., 29.])
        };
        let make = || {
            let mut n = label(Label::Wrap);
            n.style.padding.left = length(padding);
            n
        };
        let p = at(40.);
        let place = LayoutInput {
            run_mode: RunMode::PerformLayout,
            ..p
        };
        for asks in [[place, p], [p, place]] {
            let mut live = make();
            live.recount();
            let mut cx = Count::default();
            let cold = cold_answer(&mut make(), p, true, &mut cx);
            let last = if 80. - padding < 70. { 13. } else { 5. };
            for ask in asks {
                let out = trace_ask(&mut live, ask, &mut cx);
                assert_eq!(out.size, cold.size);
                assert_eq!(out.baselines, cold.baselines);
                assert_eq!(out.baselines.last, Some(last));
            }
        }
    }
}

#[test]
fn stretched_custom_leaf_reads_height_for_its_baselines() {
    let make = || {
        Tree::row(Style::default(), |r| {
            r.hug(label(Label::Midline));
        })
    };
    let mut rng = Rng(430);
    for step in 0..24 {
        let h = if step == 0 {
            40.
        } else {
            rng.pick(&[10., 25., 30., 60.])
        };
        for precision in [Precision::On, Precision::Off, Precision::Broken] {
            let mut n = make();
            n.recount();
            with_precision(precision, || {
                n.question_pass(&mut |n| {
                    let mut cx = Count::default();
                    trace_ask(n, at(20.), &mut cx);
                    let actual = trace_ask(n, at(h), &mut cx);
                    let fresh = cold_answer(&mut make(), at(h), true, &mut cx);
                    assert_eq!(fresh.baselines.first, Some(h * 0.5));
                    assert_eq!(actual.baselines == fresh.baselines, precision != Precision::Broken);
                })
            });
        }
    }
}

/// The default reads must also protect a custom leaf that declares nothing.
#[test]
fn undeclared_custom_leaf_keeps_both_lines() {
    struct Custom;
    impl Measure for Custom {
        type Cx = Count;
        fn measure(&self, cx: &mut Count, k: Size<Option<f32>>, av: Size<AvailableSpace>) -> Measured {
            Label::Midline.measure(cx, k, av)
        }
    }
    let mut n = Node::new(Style::default(), Some(Custom));
    assert!(Custom.reads().baseline_reads_height);
    n.recount();
    let mut cx = Count::default();
    trace_ask(&mut n, at(20.), &mut cx);
    let actual = trace_ask(&mut n, at(40.), &mut cx);
    assert_eq!((actual.baselines.first, actual.baselines.last), (Some(20.), Some(20.)));
}

// The pass store keeps both sizing modes. Inject eviction to force a
// second execution of the first B under a different raw key.
pub(super) fn projected_repeat_is_live_only_when_raw_inputs_differ() {
    let mut rng = Rng(397);
    for step in 0..16 {
        let a = at(20.);
        let b = LayoutInput {
            sizing_mode: SizingMode::ContentSize,
            ..a
        };
        let mut d = a;
        d.parent_size.width = Some(if step == 0 { 300. } else { rng.pick(&[15., 80., 160.]) });
        let mut direct = Passes::default();
        for ask in [a, b, a] {
            direct.record(&ask);
        }
        assert!(direct.fault(Bound::RegionRoot, false).is_some());
        for (precision, last, fault) in [
            (Precision::Off, d, false),
            (Precision::Off, a, true),
            (Precision::On, d, true),
        ] {
            let mut n = Tree::row(
                Style {
                    size: Size {
                        width: length(80.),
                        height: auto(),
                    },
                    ..Style::default()
                },
                |r| {
                    r.hug(label(Label::Word(8.)));
                },
            );
            n.recount();
            n.trace_questions();
            n.trace_variant(TraceVariant::Evict);
            with_precision(precision, || {
                n.question_pass(&mut |n| {
                    for ask in [a, b, last] {
                        trace_ask(n, ask, &mut Count::default());
                    }
                })
            });
            let qs = n.questions();
            assert!(qs.iter().all(|q| q.ran));
            assert!(qs[0].same_measure(&qs[2]));
            assert_eq!(same_request(&qs[0].raw, &qs[2].raw), last == a);
            let passes = n.passes();
            for bound in [Bound::RegionRoot, Bound::Below(3)] {
                assert_eq!(
                    passes.fault(bound, false).is_some(),
                    fault,
                    "{precision:?} {}",
                    passes.questions()
                );
            }
            assert_eq!(passes.repeated(), fault, "{precision:?} {}", passes.questions());
        }
    }
}
