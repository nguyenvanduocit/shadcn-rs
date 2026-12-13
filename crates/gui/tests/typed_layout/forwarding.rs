//! D454. Change only the available block limit within a pass, including
//! after invalidating the parent while the child answers are still cached.
use super::*;

#[derive(Clone, Copy, Debug)]
enum Shape {
    Stretch,
    Content,
    Typed,
    Keyword,
    Unused,
}

fn row(shape: Shape) -> N {
    let word = || text("word");
    let mut row = match shape {
        Shape::Stretch | Shape::Content => {
            let mut child = word();
            child.style.size.height = percent(0.5);
            child.style.aspect_ratio = Some(2.);
            let mut column = flex_column(vec![child]);
            column.style.align_self = Some(AlignItems::STRETCH);
            if matches!(shape, Shape::Content) {
                column.style.size.width = length(28.);
                column.style.flex_basis = Dimension::content();
            }
            flex_row(vec![column, word()])
        }
        Shape::Typed => {
            let mut column = flex_column((0..4).map(|_| sized(10., 20.)).collect());
            column.style.flex_wrap = FlexWrap::Wrap;
            column.style.min_size.height = length(0.);
            flex_row(vec![N::row(Style::default(), |r| {
                r.hug(column);
            })])
        }
        Shape::Keyword => {
            let mut first = N::new(Style::default(), Some(Leaf::LimitWidth));
            first.style.align_self = Some(AlignItems::STRETCH);
            first.style.size.height = Dimension::max_content();
            flex_row(vec![first, word()])
        }
        Shape::Unused => {
            let mut child = word();
            child.style.align_self = Some(AlignItems::START);
            flex_row(vec![child])
        }
    };
    if matches!(shape, Shape::Stretch | Shape::Typed) {
        row.style.flex_wrap = FlexWrap::Wrap;
    }
    row.recount();
    row
}

fn ask(shape: Shape, height: f32, layout: bool) -> taffy::LayoutInput {
    let mut p = probe(100., height);
    if matches!(shape, Shape::Typed) {
        p.known_dimensions.width = None;
    }
    if layout {
        p.run_mode = taffy::RunMode::PerformLayout;
    }
    p
}

fn exercise(
    shape: Shape,
    heights: [f32; 2],
    layout: bool,
    schedule: Schedule,
    warm: bool,
    variant: TraceVariant,
) -> (N, ima::Findings) {
    let mut n = row(shape);
    n.trace_questions();
    if warm {
        n.question_pass(&mut |n| {
            n.trace_ask_on(ask(shape, heights[0], layout), &mut Count::default(), schedule);
        });
        n.invalidate();
        if matches!(shape, Shape::Keyword) {
            // Prime one more entry with a known height. Its run reads no
            // limit. The two horizontal entries above still do.
            let child = &mut n.children[0];
            let mut other = probe(37., 19.);
            other.known_dimensions.height = Some(7.);
            child.question_pass(&mut |c| {
                c.trace_ask_on(other, &mut Count::default(), schedule);
            });
        }
    }
    n.trace_variant(variant);
    n.question_pass(&mut |n| {
        for h in heights {
            n.trace_ask_on(ask(shape, h, layout), &mut Count::default(), schedule);
        }
    });
    if warm && matches!(shape, Shape::Keyword) {
        let mut hits = n.children[0].questions().iter().filter(|q| {
            q.raw.axis == taffy::RequestedAxis::Horizontal
                && q.raw.available_space.height == AvailableSpace::Definite(heights[0])
        });
        assert!(hits.next().is_some_and(|q| !q.ran));
        assert!(hits.next().is_some_and(|q| !q.ran));
    }
    let result = ima::inspect(n.questions(), |p, lines| ima_answer_on(&mut row(shape), p, lines));
    (n, result)
}

fn verify(shape: Shape, layout: bool) {
    for s in FOUR {
        for warm in [false, true] {
            let [a, b] = if matches!(shape, Shape::Typed) {
                [40., 80.]
            } else {
                [16., 68.]
            };
            for heights in [[a, b], [b, a]] {
                let (n, result) = exercise(shape, heights, layout, s, warm, TraceVariant::Normal);
                assert_eq!(result.merges, 0, "{shape:?} {heights:?} warm={warm} {result:?}");
                assert_eq!(
                    n.questions()
                        .iter()
                        .filter(|q| q.raw.axis == taffy::RequestedAxis::Both)
                        .count(),
                    2
                );
                for (q, h) in n
                    .questions()
                    .iter()
                    .filter(|q| q.raw.axis == taffy::RequestedAxis::Both)
                    .zip(heights)
                {
                    let [w, y] = q.answer.size.map(f32::from_bits);
                    match shape {
                        Shape::Typed => assert_eq!([w, y], [if h == 40. { 20. } else { 10. }, 80.]),
                        Shape::Stretch | Shape::Content => assert_eq!(y, if h == 16. { 20. } else { 34. }),
                        Shape::Keyword | Shape::Unused => assert_eq!([w, y], [100., 20.]),
                    }
                }
                if layout {
                    let width = if matches!(shape, Shape::Keyword) {
                        heights[1]
                    } else if heights[1] == 16. {
                        28.
                    } else {
                        68.
                    };
                    let first = n.children[0].layout().size;
                    assert_eq!(first.width, width);
                    assert_eq!(n.children[1].layout().location.x, width);
                    if matches!(shape, Shape::Stretch) {
                        assert_eq!(first.height, if width == 28. { 20. } else { 34. });
                    }
                }
                if matches!(shape, Shape::Unused) {
                    assert_eq!(n.measure_entries(), 1);
                    assert!(!n.questions()[1].ran);
                }
            }
        }
    }
}

#[test]
fn edge_typed_wrap() {
    verify(Shape::Typed, false);
}
#[test]
fn edge_stretch() {
    verify(Shape::Stretch, false);
}
#[test]
fn edge_stretch_layout() {
    verify(Shape::Stretch, true);
}
#[test]
fn edge_content() {
    verify(Shape::Content, false);
}
#[test]
fn edge_keyword() {
    verify(Shape::Keyword, true);
}
#[test]
fn unused_forward() {
    verify(Shape::Unused, false);
}

#[test]
fn broken_forwards() {
    for schedule in FOUR {
        for (shape, layout, warm, variant) in [
            (Shape::Keyword, true, false, TraceVariant::SkipPropagation),
            (Shape::Typed, false, false, TraceVariant::SkipForwardValue),
            (Shape::Keyword, true, true, TraceVariant::LastRunOnHit),
            (Shape::Keyword, true, false, TraceVariant::DropKeywordForward),
        ] {
            let heights = if matches!(shape, Shape::Typed) {
                [40., 80.]
            } else {
                [16., 68.]
            };
            let (_, f) = exercise(shape, heights, layout, schedule, warm, variant);
            assert_eq!(f.merges, 1, "{variant:?} {schedule:?} {f:?}");
        }
        let (n, f) = exercise(
            Shape::Unused,
            [16., 68.],
            false,
            schedule,
            false,
            TraceVariant::ForwardIsRead,
        );
        assert_eq!((n.measure_entries(), f.splits), (2, 1));
    }
}

pub(super) fn generated(seed: u64) {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for shape in [Shape::Stretch, Shape::Content, Shape::Typed, Shape::Keyword] {
        let mut heights = [rng.pick(&[12., 16., 28., 40.]), rng.pick(&[60., 64., 68., 80.])];
        if rng.below(2) == 0 {
            heights.reverse();
        }
        let layout = !matches!(shape, Shape::Typed) && (matches!(shape, Shape::Keyword) || rng.below(2) == 0);
        let warm = rng.below(2) == 0;
        let mut first = None;
        for schedule in FOUR {
            let (n, f) = exercise(shape, heights, layout, schedule, warm, TraceVariant::Normal);
            assert_eq!(
                (f.merges, f.repeats),
                (0, 0),
                "seed {seed} {shape:?} {schedule:?} {heights:?} {f:?}"
            );
            let answers: Vec<_> = n
                .questions()
                .iter()
                .map(|q| (q.answer.size, q.answer.baselines, q.boxes.clone(), q.ran))
                .collect();
            assert_eq!(
                first.get_or_insert_with(|| answers.clone()),
                &answers,
                "seed {seed} {shape:?} {schedule:?}"
            );
        }
    }
}

fn grid(areas: bool, fixed: bool, track: f32, gap: f32) -> N {
    let mut first = N::new(Style::default(), Some(Leaf::Line(3.)));
    first.style.size.height = length(10.);
    first.style.grid_row = line(2);
    let mut second = N::new(Style::default(), Some(Leaf::Line(4.)));
    second.style.size.height = percent(0.5);
    second.style.grid_row = line(2);
    second.style.align_self = Some(AlignItems::BASELINE);
    let mut grid = sized(100., 40.);
    grid.style.display = Display::Grid;
    grid.style.grid_template_columns = vec![length(40.); 2];
    grid.style.grid_template_rows = vec![repeat("auto-fill", vec![length(track)])];
    grid.style.gap.height = length(gap);
    if areas {
        grid.style.grid_template_areas = Some(taffy::GridTemplateAreas {
            areas: Default::default(),
            row_count: 2,
            column_count: 2,
        });
    }
    if fixed {
        grid.style.grid_auto_rows = vec![length(10.)];
    }
    grid.children = vec![first, second];
    grid.recount();
    grid
}

#[test]
fn edge_grid_area() {
    for s in FOUR {
        // A 20 px repeat fits twice exactly. One pixel of gap puts the
        // second line back on the area's first auto track.
        for (areas, fixed, track, gap, index, line) in [
            (false, false, 30., 0., 0, 33.),
            (true, false, 30., 0., 0, 33.),
            (true, true, 30., 0., 1, 34.),
            (true, false, 20., 0., 1, 24.),
            (true, false, 20., 1., 0, 24.),
        ] {
            let mut p = probe(100., 40.);
            p.known_dimensions.height = Some(40.);
            let mut n = grid(areas, fixed, track, gap);
            n.trace_questions();
            let mut measured = taffy::LayoutOutput::HIDDEN;
            n.question_pass(&mut |n| {
                measured = n.trace_ask_on(p, &mut Count::default(), s);
            });
            let demands: Vec<_> = n
                .children
                .iter()
                .enumerate()
                .filter_map(|(i, c)| c.questions().iter().any(|q| q.wants_baselines).then_some(i))
                .collect();
            p.run_mode = taffy::RunMode::PerformLayout;
            let placed = grid(areas, fixed, track, gap).trace_ask_on(p, &mut Count::default(), s);
            assert_eq!(placed.baselines.first, Some(line));
            assert_eq!(measured.size, placed.size);
            assert_eq!(
                (demands, measured.baselines),
                (vec![index], placed.baselines),
                "areas={areas} fixed={fixed} track={track} gap={gap}"
            );
        }
    }
}
