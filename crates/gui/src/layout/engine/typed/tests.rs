//! `typed::limits` and `Node::asked` (D091, rule 2): a typed node's key is
//! the pair of limits its `frame` reads.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "a seeded test: small numbers"
)]

use taffy::prelude::{TaffyMaxContent, auto, length, percent};
use taffy::{
    AvailableSpace, BoxSizing, LayoutInput, LengthPercentage, Line, Rect, RequestedAxis, RunMode, Size, SizingMode,
};

use super::frame;
use crate::layout::engine::{Measure, Measured, Node, NodeStyle};

type Style = taffy::Style<String>;

fn intrinsic_width_query() -> LayoutInput {
    LayoutInput {
        run_mode: RunMode::ComputeSize,
        sizing_mode: SizingMode::ContentSize,
        axis: RequestedAxis::Horizontal,
        known_dimensions: Size::NONE,
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size: Size::NONE,
        available_space: Size::MAX_CONTENT,
        vertical_margins_are_collapsible: Line::FALSE,
    }
}

#[test]
fn intrinsic_flags_normalize_before_typed_limits() {
    use crate::layout::BoxStyle;
    use crate::layout::boxstyle::Len;

    let mut style = BoxStyle {
        width_ignores_content: true,
        ..BoxStyle::default()
    };
    style.size.width = Len::Px(90.0);
    style.min_size.width = Len::Px(20.0);
    style.padding.left = 6.0;
    style.padding.right = 4.0;
    let node = Node::row(style, |row| {
        row.hug(Node::new(BoxStyle::default(), Some(Fixed)));
    });
    let mut input = intrinsic_width_query();
    assert_eq!(node.asked(input).known_dimensions.width, Some(10.0));
    input.sizing_mode = SizingMode::InherentSize;
    assert_eq!(node.asked(input).known_dimensions.width, Some(90.0));
}

#[test]
fn intrinsic_flags_resolve_ratio_transfers_and_leave_hidden_boxes_alone() {
    use crate::layout::{BoxStyle, boxstyle::Len};

    let mut node = Node::<_, Fixed>::new(
        BoxStyle {
            preferred: crate::layout::engine::Ratio::new(2.0),
            width_ignores_content: true,
            ..BoxStyle::default()
        },
        None,
    );
    let mut input = intrinsic_width_query();
    input.known_dimensions.height = Some(50.0);
    assert_eq!(node.asked(input).known_dimensions.width, Some(100.0));

    input.sizing_mode = SizingMode::InherentSize;
    input.known_dimensions.height = None;
    node.style.size.height = Len::Px(50.0);
    assert_eq!(node.asked(input).known_dimensions.width, Some(100.0));

    node.style.size.height = Len::Auto;
    node.style.min_size.height = Len::Px(20.0);
    node.style.min_size.width = Len::Px(10.0);
    assert_eq!(node.asked(input).known_dimensions.width, Some(40.0));
    node.style.max_size.width = Len::Px(30.0);
    assert_eq!(node.asked(input).known_dimensions.width, Some(30.0));

    node.style.display = taffy::Display::None;
    assert_eq!(node.asked(input), input);
}

#[test]
fn intrinsic_flags_skip_the_leaf_pair_shortcut() {
    use super::super::{RunStats, Schedule, View};
    use crate::layout::BoxStyle;
    use crate::text::TextSystem;

    let leaf = Node::new(
        BoxStyle {
            width_ignores_content: true,
            ..BoxStyle::default()
        },
        Some(rounding_leaf()),
    );
    let mut parent = Node::new(BoxStyle::default(), None);
    parent.children.push(leaf);
    let max = intrinsic_width_query();
    let min = LayoutInput {
        available_space: Size {
            width: AvailableSpace::MinContent,
            ..max.available_space
        },
        ..max
    };
    let mut stats = RunStats::default();
    let mut text = TextSystem::new();
    let mut view = View {
        node: &mut parent,
        cx: &mut text,
        schedule: Schedule::default(),
        stats: &mut stats,
        placing_root: false,
        grid_measure: None,
        oof_area: taffy::Size::NONE,
    };
    for p in [max, min] {
        view.child_layout(taffy::NodeId::new(0), p, None);
    }
    assert_eq!(view.stats.measures, 0);
    view.node
        .children
        .first_mut()
        .expect("marked leaf")
        .style
        .width_ignores_content = false;
    for p in [max, min] {
        view.child_layout(taffy::NodeId::new(0), p, None);
    }
    assert_eq!(view.stats.measures, 1);
}

fn rounding_leaf() -> crate::layout::Leaf {
    use crate::Color;
    use crate::layout::Leaf;
    use crate::style::ResolvedText;

    Leaf::Text {
        content: "Invalid".into(),
        text: ResolvedText {
            tracking: 0.013,
            nowrap: true,
            ..ResolvedText::root(Color::BLACK)
        },
        runs: [].into(),
        objects: Vec::new(),
        width_rounds_up: true,
    }
}

#[test]
fn intrinsic_flags_distinguish_known_and_available_widths_in_the_leaf_cache() {
    use super::super::{RunStats, Schedule, compute};
    use crate::layout::BoxStyle;
    use crate::text::TextSystem;

    let leaf = rounding_leaf();
    let mut text = TextSystem::new();
    let mut input = intrinsic_width_query();
    input.available_space.width = AvailableSpace::Definite(100.0);
    let expected = leaf.measure(&mut text, Size::NONE, input.available_space).size.width;
    let mut node = Node::new(BoxStyle::default(), Some(leaf));
    let schedule = Schedule::default();
    let mut stats = RunStats::default();
    let mut layout = |input| {
        compute(&mut node, input, None, &mut text, schedule, &mut stats)
            .size
            .width
    };
    let mut known = input;
    known.known_dimensions.width = Some(100.0);
    assert_eq!(layout(known), 100.0);
    assert_eq!(layout(input), expected);
}

#[derive(Debug)]
struct Fixed;

impl Measure for Fixed {
    type Cx = ();
    fn measure(&self, (): &mut (), _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured {
        Measured::size(Size {
            width: 10.0,
            height: 10.0,
        })
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

const VALUES: [f32; 7] = [0.0, 4.0, 40.0, 100.0, 300.0, 400.0, f32::NAN];

fn dimension<T: taffy::prelude::FromLength + taffy::prelude::FromPercent + taffy::prelude::TaffyAuto>(
    r: &mut Rng,
) -> T {
    match r.below(4) {
        0 => length(r.pick(&VALUES)),
        1 => percent(0.5),
        _ => auto(),
    }
}

fn space(r: &mut Rng) -> AvailableSpace {
    match r.below(3) {
        0 => AvailableSpace::Definite(r.pick(&VALUES)),
        1 => AvailableSpace::MinContent,
        _ => AvailableSpace::MaxContent,
    }
}

fn known(r: &mut Rng) -> Option<f32> {
    (r.below(3) == 0).then(|| r.pick(&VALUES))
}

fn style(r: &mut Rng) -> Style {
    let p = LengthPercentage::length(r.pick(&[0.0, 3.0, 8.0]));
    Style {
        size: Size {
            width: dimension(r),
            height: dimension(r),
        },
        min_size: Size {
            width: dimension(r),
            height: dimension(r),
        },
        max_size: Size {
            width: dimension(r),
            height: dimension(r),
        },
        padding: Rect {
            left: p,
            right: if r.below(4) == 0 {
                LengthPercentage::percent(0.1)
            } else {
                p
            },
            top: p,
            bottom: p,
        },
        box_sizing: r.pick(&[BoxSizing::BorderBox, BoxSizing::ContentBox]),
        ..Style::default()
    }
}

fn input(r: &mut Rng) -> LayoutInput {
    LayoutInput {
        run_mode: r.pick(&[RunMode::ComputeSize, RunMode::ComputeSize, RunMode::PerformLayout]),
        sizing_mode: r.pick(&[SizingMode::InherentSize, SizingMode::ContentSize]),
        axis: r.pick(&[RequestedAxis::Horizontal, RequestedAxis::Vertical, RequestedAxis::Both]),
        known_dimensions: Size {
            width: known(r),
            height: known(r),
        },
        known_dimensions_are_definite: Size {
            width: r.below(2) == 0,
            height: r.below(2) == 0,
        },
        parent_size: Size {
            width: known(r),
            height: known(r),
        },
        available_space: Size {
            width: space(r),
            height: space(r),
        },
        vertical_margins_are_collapsible: Line::FALSE,
    }
}

/// `asked` is idempotent, and `frame` reads the question it writes as it
/// reads the input it was given (save the height of a width asked alone
/// where the width reads no height, which `asked` drops on purpose).
/// NaN and percentages included (failure class 5).
#[test]
fn asked_is_idempotent_and_frame_reads_it_as_it_reads_the_input() {
    let calc = <Style as NodeStyle>::calc;
    for seed in 0..20_000_u64 {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut node: Node<Style, Fixed> = Node::row(style(&mut r), |row| {
            row.hug(Node::new(Style::default(), Some(Fixed)));
        });
        node.width_reads_height = r.below(2) == 0;
        let given = input(&mut r);
        let asked = node.asked(given);
        let again = node.asked(asked);
        assert_eq!(
            format!("{asked:?}"),
            format!("{again:?}"),
            "seed {seed}: not idempotent"
        );
        let style = node.style.view();
        let (a, b) = (frame(&style, &given, calc), frame(&style, &asked, calc));
        let alone = given.run_mode == RunMode::ComputeSize
            && given.axis == RequestedAxis::Horizontal
            && !node.width_reads_height;
        if alone {
            assert_eq!(
                format!("{:?}", a.w),
                format!("{:?}", b.w),
                "seed {seed}: {given:?} -> {asked:?}"
            );
            assert_eq!(
                format!("{:?}", (a.pb, a.min, a.max)),
                format!("{:?}", (b.pb, b.min, b.max)),
                "seed {seed}"
            );
        } else {
            assert_eq!(
                format!("{a:?}"),
                format!("{b:?}"),
                "seed {seed}: {given:?} -> {asked:?}"
            );
        }
    }
}

/// Two widths its own max clamps to one are one key: `AtMost(300)` and
/// `AtMost(400)` under a `max-width` of 100 are both `AtMost(100)`.
#[test]
fn two_widths_its_max_clamps_to_one_are_one_key() {
    let mut node: Node<Style, Fixed> = Node::row(
        Style {
            max_size: Size {
                width: length(100.0),
                height: auto(),
            },
            ..Style::default()
        },
        |row| {
            row.hug(Node::new(Style::default(), Some(Fixed)));
        },
    );
    node.width_reads_height = false;
    let at = |w: f32| LayoutInput {
        run_mode: RunMode::ComputeSize,
        sizing_mode: SizingMode::InherentSize,
        axis: RequestedAxis::Both,
        known_dimensions: Size::NONE,
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size: Size::NONE,
        available_space: Size {
            width: AvailableSpace::Definite(w),
            height: AvailableSpace::MaxContent,
        },
        vertical_margins_are_collapsible: Line::FALSE,
    };
    assert_eq!(node.asked(at(300.0)), node.asked(at(400.0)));
    assert_eq!(
        node.asked(at(300.0)).available_space.width,
        AvailableSpace::Definite(100.0)
    );
}
