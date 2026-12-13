//! D439. Vary one input while a parent holds a pass open.
use super::*;

// D441. Keep the numerical proposal fixed while switching its CSS basis.
fn basis() -> N {
    let mut word = text("word");
    word.style.flex_basis = percent(0.5);
    word.style.min_size.height = zero();
    flex_column(vec![word])
}

fn wrap() -> N {
    let mut node = flex_column((0..3).map(|_| sized(10., 20.)).collect());
    node.style.flex_wrap = FlexWrap::Wrap;
    node.style.min_size.height = zero();
    node
}

fn ratio_item() -> N {
    let mut item = text("word");
    item.style.aspect_ratio = Some(2.);
    item.style.size.height = percent(0.5);
    flex_column(vec![item])
}

fn paragraph() -> N {
    let mut n = N::new(Style::default(), Some(Leaf::Limit));
    n.style.size.height = length(50.);
    n.children.push(N::new(Style::default(), Some(Leaf::Limit)));
    n
}

fn exact(h: f32, place: bool) -> taffy::LayoutInput {
    let mut p = probe(80., h);
    p.known_dimensions.height = Some(h);
    if place {
        p.run_mode = taffy::RunMode::PerformLayout;
    }
    p
}

fn flip(mut p: taffy::LayoutInput) -> [taffy::LayoutInput; 2] {
    [false, true].map(|v| {
        p.known_dimensions_are_definite.height = v;
        p
    })
}

#[test]
fn basis_measure_and_layout() {
    for place in [false, true] {
        let inputs = flip(exact(100., place));
        assert_eq!(ima_answer(basis(), inputs[1]).output.baselines.first, Some(50.));
        assert_eq!(ask(basis, TraceVariant::Normal, &inputs).merges, 0);
    }
}

#[test]
fn wrap_layout() {
    let make = || {
        let mut node = flex_column(vec![text("word"), text("word")]);
        node.style.flex_wrap = FlexWrap::Wrap;
        node
    };
    let inputs = flip(exact(30., true));
    assert_ne!(ima_answer(make(), inputs[0]).boxes, ima_answer(make(), inputs[1]).boxes);
    assert_eq!(ask(make, TraceVariant::Normal, &inputs).merges, 0);
}

#[test]
fn wrap_known_height() {
    let mut p = exact(40., false);
    p.known_dimensions.width = None;
    p.available_space.width = AvailableSpace::Definite(80.);
    let inputs = flip(p);
    assert_eq!(inputs.map(|p| ima_answer(wrap(), p).output.size.width), [10., 20.]);
    assert_eq!(ask(wrap, TraceVariant::Normal, &inputs).merges, 0);
}

fn retained(make: fn() -> N, heights: &[(Option<f32>, Option<f32>, Option<f32>)]) {
    let space = Size {
        width: AvailableSpace::Definite(80.),
        height: AvailableSpace::MaxContent,
    };
    for s in FOUR {
        let build = |(height, max, basis): (Option<f32>, Option<f32>, Option<f32>)| {
            let mut item = make();
            item.style.flex_basis = basis.map_or_else(auto, length);
            let mut n = flex_column(vec![item]);
            n.style.size.width = length(80.);
            n.style.size.height = height.map_or_else(auto, length);
            n.style.max_size.height = max.map_or_else(auto, length);
            n
        };
        let mut n = build(heights[0]);
        n.recount();
        n.trace_questions();
        for &style in heights {
            let mut fresh = build(style);
            fresh.recount();
            n.style = fresh.style.clone();
            if n.children[0].style != fresh.children[0].style {
                n.children[0].style = fresh.children[0].style.clone();
                let change = n.children[0].settle(true, false, Change::None);
                n.settle_child(0, change);
            }
            n.settle(true, false, Change::None);
            n.compute_root(space, &mut Count::default(), s);
            fresh.compute_root(space, &mut Count::default(), SEQUENTIAL);
            assert_eq!(engine_boxes(&n), engine_boxes(&fresh), "{style:?} {s:?}");
        }
    }
}

#[test]
fn table_cell_requests() {
    let cell = |n: N| {
        let mut style = padded(8.);
        style.padding.top = length(8.);
        style.padding.bottom = length(8.);
        style.align_items = AlignItems::CENTER;
        css_box(style, vec![n])
    };
    let mut row = css_box(
        Style {
            display: Display::Grid,
            grid_template_columns: vec![
                length(40.),
                minmax(length(0.), fr(1.)),
                minmax(length(0.), fr(2.)),
                minmax(length(0.), fr(1.)),
                minmax(length(0.), fr(1.)),
            ],
            ..Style::default()
        },
        vec![
            cell(sized(16., 16.)),
            cell(text("x@y.net")),
            cell(text("Customer number 0")),
            cell(text("$42.00")),
            cell(css_box(padded(8.), vec![text("active")])),
        ],
    );
    row.style.border.bottom = length(1.);
    let mut table = flex_column(vec![flex_column(vec![row])]);
    table.style.size.width = length(1200.);
    let mut root = flex_column(vec![table]);
    root.style.overflow = Point {
        x: taffy::Overflow::Scroll,
        y: taffy::Overflow::Scroll,
    };
    root.recount();
    let stats = root.compute_root(
        Size {
            width: AvailableSpace::Definite(1200.),
            height: AvailableSpace::Definite(800.),
        },
        &mut Count::default(),
        SEQUENTIAL,
    );
    assert!(stats.misses <= 34, "{stats:?}");
}

#[test]
fn retained_root() {
    retained(basis, &[(None, None, None), (Some(20.), None, None)]);
}

#[test]
fn retained_wrap() {
    retained(wrap, &[(None, Some(40.), None), (Some(40.), None, None)]);
}

#[test]
fn generated_definiteness() {
    for make in [basis, wrap, ratio_item] {
        let mut r = Rng(441);
        for _ in 0..4 {
            let h = r.pick(&[20., 30., 40., 60., 100.]);
            let mut edits = [(None, Some(h), None), (Some(h), None, None), (None, None, Some(h))];
            retained(make, &edits);
            edits.reverse();
            retained(make, &edits);
            for place in [false, true] {
                let mut pair = flip(exact(h, place));
                for _ in 0..2 {
                    assert_eq!(ask(make, TraceVariant::Normal, &pair).merges, 0);
                    pair.reverse();
                }
            }
        }
    }
}

#[test]
fn retained_inline() {
    retained(
        paragraph,
        &[
            (Some(60.), None, None),
            (Some(90.), None, None),
            (Some(60.), None, None),
        ],
    );
}

fn paragraph_limits() -> [taffy::LayoutInput; 2] {
    [10., 40.].map(|h| {
        let mut p = exact(50., true);
        p.available_space.height = AvailableSpace::Definite(h);
        p
    })
}

#[test]
fn inline_limit() {
    let pair = paragraph_limits();
    assert_ne!(
        ima_answer(paragraph(), pair[0]).boxes,
        ima_answer(paragraph(), pair[1]).boxes
    );
    assert_eq!(ask(paragraph, TraceVariant::Normal, &pair).merges, 0);
}

fn margin_box() -> N {
    let mut word = text("word");
    word.style.display = Display::Block;
    word.style.margin.top = length(10.);
    word.style.margin.bottom = length(6.);
    block(Display::Block, (0., 0.), vec![word])
}

fn margins() -> [taffy::LayoutInput; 4] {
    [0, 1, 2, 3].map(|i| {
        let mut p = exact(100., false);
        p.vertical_margins_are_collapsible = taffy::Line {
            start: i & 1 != 0,
            end: i & 2 != 0,
        };
        p
    })
}

#[test]
fn margin_cells() {
    for s in FOUR {
        let mut n = margin_box();
        n.recount();
        n.trace_questions();
        n.question_pass(&mut |n| {
            for p in margins() {
                n.trace_ask_on(p, &mut Count::default(), s);
            }
        });
        let q = n.questions();
        assert_ne!(q[0].answer, q[1].answer);
        assert!(!q[0].same_measure(&q[1]));
        assert!(!n.passes().repeated());
        assert_eq!(n.passes().fault(gui::layout::engine::Bound::RegionRoot, true), None);
        assert_eq!(ima::inspect(q, |p| ima_answer(margin_box(), p)).merges, 0);
    }
}

#[test]
fn margin_oracle() {
    for s in FOUR {
        let mut n = margin_box();
        n.recount();
        n.trace_questions();
        n.question_pass(&mut |n| {
            for p in &margins()[..2] {
                n.trace_ask_on(*p, &mut Count::default(), s);
            }
        });
        let mut q = n.questions().to_vec();
        q[1].ran = false;
        q[1].source = q[0].source;
        q[1].answer = q[0].answer;
        assert_eq!(ima::inspect(&q, |p| ima_answer(margin_box(), p)).merges, 1);
    }
}

#[test]
fn after_layout() {
    let asks = [exact(50., true), exact(50., false), probe(80., 50.)];
    let f = ask(|| text("word"), TraceVariant::Normal, &asks[..2]);
    assert_eq!((f.measures, f.merges), (0, 0));
    let natural = ask(|| text("word"), TraceVariant::Normal, &asks);
    assert_eq!((natural.measures, natural.merges), (1, 0));
}

#[test]
fn corrupted_hits() {
    let b = flip(exact(100., false));
    assert_eq!(ask(basis, TraceVariant::ForgetDefiniteness, &b).merges, 1);
    assert_eq!(ask(basis, TraceVariant::IgnoreMask, &b).merges, 1);
    assert_eq!(ask(paragraph, TraceVariant::ForgetLimit, &paragraph_limits()).merges, 1);
    for v in [TraceVariant::CorruptMargin, TraceVariant::CorruptThrough] {
        assert_eq!(ask(margin_box, v, &[margins()[0]; 2]).merges, 1);
    }
}

fn ask(make: impl Fn() -> N, variant: TraceVariant, asks: &[taffy::LayoutInput]) -> ima::Findings {
    let mut result = ima::Findings::default();
    let mut first = None;
    for schedule in FOUR {
        let mut n = make();
        n.recount();
        n.trace_questions();
        n.trace_variant(variant);
        n.question_pass(&mut |n| {
            for &p in asks {
                n.trace_ask_on(p, &mut Count::default(), schedule);
            }
        });
        let f = ima::inspect(n.questions(), |p| ima_answer(make(), p));
        let expected = first.get_or_insert((f.measures, f.repeats, f.merges, f.splits));
        assert_eq!(*expected, (f.measures, f.repeats, f.merges, f.splits), "{schedule:?}");
        result = f;
    }
    result
}

#[test]
fn unread_column_keyword() {
    for w in [66., 6.] {
        let asks = [AvailableSpace::MinContent, AvailableSpace::MaxContent].map(|limit| {
            let mut p = probe(w, 0.);
            p.axis = taffy::RequestedAxis::Vertical;
            p.sizing_mode = taffy::SizingMode::ContentSize;
            p.available_space.height = limit;
            p
        });
        let make = || flex_column(vec![text("same answer")]);
        let f = ask(make, TraceVariant::Normal, &asks);
        assert_eq!((f.measures, f.splits, f.merges), (1, 0, 0), "{f:?}");
        assert_eq!(ask(make, TraceVariant::KeyHeight, &asks).splits, 1);
    }
}

#[test]
fn unused_block() {
    let asks = [AvailableSpace::MinContent, AvailableSpace::MaxContent].map(|h| {
        let mut p = probe(80., 0.);
        p.axis = taffy::RequestedAxis::Vertical;
        p.sizing_mode = taffy::SizingMode::ContentSize;
        p.available_space.height = h;
        p
    });
    let make = || {
        flex_column(vec![block(
            Display::Block,
            (0., 0.),
            vec![N::new(Style::default(), Some(Leaf::Limit))],
        )])
    };
    let f = ask(make, TraceVariant::Normal, &asks);
    assert_eq!((f.measures, f.splits, f.merges), (1, 0, 0));
}

#[test]
fn wrapped_column_reads_available_height() {
    let make = || {
        let mut n = flex_column(vec![sized(10., 20.), sized(10., 20.)]);
        n.style.flex_wrap = FlexWrap::Wrap;
        n
    };
    let asks = [AvailableSpace::MinContent, AvailableSpace::MaxContent].map(|h| {
        let mut p = probe(80., 0.);
        p.available_space.height = h;
        p
    });
    assert_ne!(
        ima_answer(make(), asks[0]).output.size,
        ima_answer(make(), asks[1]).output.size
    );
    assert_eq!(ask(make, TraceVariant::Normal, &asks).merges, 0);
    assert_eq!(ask(make, TraceVariant::DropAvailableHeight, &asks).merges, 1);
}

#[test]
fn centred_line_reads_height() {
    let make = || {
        N::column(
            Style {
                justify_content: JustifyContent::CENTER,
                ..Style::default()
            },
            |c| {
                c.hug(N::new(Style::default(), Some(Leaf::Lined(7.))));
            },
        )
    };
    let asks = [20., 40.].map(|h| {
        let mut p = probe(80., h);
        p.known_dimensions.height = Some(h);
        p
    });
    assert_eq!(ask(make, TraceVariant::Normal, &asks).merges, 0);
    assert_eq!(ask(make, TraceVariant::DropLineHeight, &asks).merges, 1);
}

#[test]
fn leaf_receives_only_declared_fields() {
    struct Width;
    impl Measure for Width {
        type Cx = Count;
        fn reads(&self) -> MeasureReads {
            MeasureReads::WIDTH_ONLY
        }
        fn measure(&self, count: &mut Count, known: Size<Option<f32>>, available: Size<AvailableSpace>) -> Measured {
            count.0 += 1;
            assert_eq!(known.height, None);
            assert_eq!(available.height, AvailableSpace::MaxContent);
            Size {
                width: 10.,
                height: 10.,
            }
            .into()
        }
    }
    for s in FOUR {
        let mut node = Node::<Style, _>::new(Style::default(), Some(Width));
        node.recount();
        let mut count = Count::default();
        let mut width_only = exact(20., false);
        width_only.axis = taffy::RequestedAxis::Horizontal;
        width_only.known_dimensions.width = None;
        node.trace_ask_on(width_only, &mut count, s);
        assert!(count.0 > 0, "exercise the width-only callback");
        for h in [10., 40.] {
            for place in [false, true] {
                let p = exact(h, place);
                node.trace_ask_on(p, &mut Count::default(), s);
            }
        }
    }
}

#[test]
fn chain_slopes() {
    for s in FOUR {
        let chains = scan_chains();
        for ((name, level), first) in [(RATIO_CHAIN, false), (chains[1], true), (chains[2], true)] {
            let samples = ima_depth_samples(level, first, false, s);
            let (_, per_node, growth) = ima::complexity(&samples);
            if std::env::var_os("IMA_REPORT").is_some() {
                eprintln!("IMA R5 {name} {s:?} {samples:?} {per_node} {growth}");
            }
            assert!(per_node <= 0. && growth <= 0., "{name} {s:?} {samples:?}");
        }
    }
}

#[test]
fn generated_proposal_sources() {
    fn visit(d: &Desc, n: &N, path: &str, bounds: &mut impl Iterator<Item = usize>, issues: &mut Vec<String>) {
        let model = bounds.next().expect("node bounds");
        let mut label = if d.css {
            format!("{:?}", d.css_kind)
        } else {
            d.kind.map_or_else(|| "leaf".to_owned(), |k| format!("{k:?}"))
        };
        if d.ratio.is_some() {
            label.push('R');
        }
        if d.baseline {
            label.push('B');
        }
        if d.hidden {
            label.push('H');
        }
        if d.percent_height.is_some() {
            label.push('%');
        }
        if d.size.is_some() && d.percent_height.is_none() && !d.auto_height {
            label.push('F');
        }
        let path = format!("{path}/{label}");
        let runs: Vec<_> = n
            .questions()
            .iter()
            .filter(|q| q.ran && q.kind() == QuestionKind::Measure)
            .collect();
        for (i, run) in runs.iter().enumerate() {
            if runs[..i].iter().any(|previous| previous.same_measure(run)) {
                issues.push(format!("{path} repeated {:?}", run.key));
            }
        }
        if runs.len() > model {
            let axes = runs
                .iter()
                .map(|q| {
                    format!(
                        "{}{:?} {:?}x{:?} {:?}x{:?}⇒{:?}",
                        if q.intrinsic_origin { "*" } else { "" },
                        q.raw.axis,
                        q.raw.known_dimensions.width,
                        q.raw.known_dimensions.height,
                        q.raw.available_space.width,
                        q.raw.available_space.height,
                        q.answer.size.map(f32::from_bits)
                    )
                })
                .collect::<Vec<_>>();
            if std::env::var_os("IMA_REPORT").is_some() {
                eprintln!("IMA over {path} {model} {axes:?}");
            }
        }
        for (c, desc) in n.children.iter().zip(&d.children) {
            visit(desc, c, &path, bounds, issues);
        }
    }
    let mut issues = Vec::new();
    for seed in generator_seeds(300) {
        let (d, space) = seeded(seed);
        let mut n = build(&d);
        n.recount();
        n.trace_questions();
        n.compute_root(space, &mut Count::default(), SEQUENTIAL);
        let mut model = vec![];
        ima::bounds(&d, 0, &mut model);
        visit(&d, &n, &seed.to_string(), &mut model.into_iter(), &mut issues);
    }
    assert!(issues.is_empty(), "{}", issues.join("\n"));
}

fn verify(n: &N, d: &Desc) {
    let mut model = vec![];
    ima::bounds(d, 0, &mut model);
    fn visit(n: &N, d: &Desc, bounds: &mut impl Iterator<Item = usize>) {
        let bound = bounds.next().expect("each node settled");
        let f = ima::inspect(n.questions(), |p| {
            let mut fresh = build(d);
            fresh.replay_chain();
            ima_answer(fresh, p)
        });
        assert!(f.layouts <= 1 && f.repeats == 0 && f.merges == 0, "{bound} {f:?}");
        for (child, desc) in n.children.iter().zip(&d.children) {
            visit(child, desc, bounds);
        }
    }
    visit(n, d, &mut model.into_iter());
}

fn part(r: &mut Rng) -> Desc {
    Desc {
        size: None,
        minw: None,
        maxw: None,
        text: None,
        ..leaf(r, Item::default())
    }
}

#[test]
fn generated_chains() {
    for depth in [8, 12, 16, 20, 24] {
        for ratio in [true, false] {
            let mut r = Rng(1085 + depth);
            let word = |r: &mut Rng| Desc {
                text: Some("word".to_owned()),
                ..part(r)
            };
            let mut d = word(&mut r);
            for level in 0..depth {
                let mut side = word(&mut r);
                if (level % 2 == 0) != ratio {
                    side.item = Item::of(Slot::Hug);
                    d.item = Item::of(Slot::Fill(1.));
                    d = Desc {
                        kind: Some(Kind::Row),
                        children: vec![side, d],
                        ..part(&mut r)
                    };
                } else {
                    let mut css = |kind, children| Desc {
                        css: true,
                        css_kind: kind,
                        children,
                        ..part(&mut r)
                    };
                    d = css(Css::FlexColumn, vec![d, side]);
                    if ratio {
                        d = css(Css::FlexColumn, vec![d]);
                        d.ratio = Some(2.);
                    } else {
                        d = css(Css::FlexRow, vec![d]);
                        d = css(Css::FrGrid, vec![d]);
                    }
                }
            }
            for s in FOUR {
                let mut n = build(&d);
                n.recount();
                n.trace_questions();
                n.compute_root(ima_space(), &mut Count::default(), s);
                verify(&n, &d);
            }
        }
    }
}

#[test]
fn generated_block_basis_edits() {
    for schedule in FOUR {
        for seed in 0..8 {
            let mut r = Rng(1_127 + seed);
            let item = Desc {
                ratio: Some(2.),
                text: Some(words(&mut r)),
                ..part(&mut r)
            };
            let other = Desc {
                size: Some((10., r.pick(&[40., 80.]))),
                ..part(&mut r)
            };
            let mut d = Desc {
                css: true,
                css_kind: Css::FlexRow,
                baseline: seed % 2 == 0,
                ratio: (seed % 2 != 0).then_some(2.),
                children: vec![item, other],
                ..part(&mut r)
            };
            let mut n = build(&d);
            n.recount();
            n.trace_questions();
            for height in [None, Some(0.5), Some(0.25), None] {
                d.children[0].percent_height = height;
                change(&mut n, &[0], &d, true);
                n.compute_root(ima_space(), &mut Count::default(), schedule);
                verify(&n, &d);
                let mut cold = build(&d);
                cold.recount();
                cold.compute_root(ima_space(), &mut Count::default(), SEQUENTIAL);
                assert_eq!(engine_boxes(&n), engine_boxes(&cold));
            }
        }
    }
}
