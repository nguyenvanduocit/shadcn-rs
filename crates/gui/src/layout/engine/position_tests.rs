mod intrinsic;

use super::{Change, Measure, Measured, Node, Schedule};
use taffy::prelude::*;
use taffy::{Overflow, Point};

struct Leaf;

impl Measure for Leaf {
    type Cx = ();
    fn measure(&self, (): &mut (), _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured {
        Size::ZERO.into()
    }
}

type BoxNode = Node<Style<String>, Leaf>;

#[derive(Clone, Copy)]
struct Model {
    parent: Display,
    position: Position,
    width: f32,
    overflow: Overflow,
}

fn fixed(width: f32, position: Position) -> BoxNode {
    BoxNode::new(
        Style {
            position,
            size: Size {
                width: length(width),
                height: length(20.0),
            },
            ..Style::default()
        },
        Some(Leaf),
    )
}

fn container(display: Display, position: Position, children: Vec<BoxNode>) -> BoxNode {
    let mut n = BoxNode::new(
        Style {
            display,
            position,
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
        None,
    );
    n.children = children;
    n
}

impl Model {
    fn build(self) -> BoxNode {
        let mut switching = container(
            Display::Flex,
            self.position,
            vec![fixed(self.width, Position::Static), fixed(65.0, Position::Absolute)],
        );
        switching.style.overflow = Point {
            x: self.overflow,
            y: self.overflow,
        };
        let parent = container(self.parent, Position::Relative, vec![switching]);
        let wrapper = container(
            Display::Block,
            Position::Static,
            vec![parent, fixed(40.0, Position::Static)],
        );
        let mut root = container(Display::Flex, Position::Relative, vec![wrapper]);
        root.recount();
        root
    }
}

fn settle(n: &mut BoxNode, slot: usize, change: Change, indexed: bool) -> Change {
    if indexed {
        n.settle_child(slot, change)
    } else {
        n.settle(false, false, change)
    }
}

fn layout(n: &mut BoxNode) {
    n.compute_root(Size::MAX_CONTENT, &mut (), Schedule::default());
}

/// What `place` asks to know whether a run moved a box no node between tells of.
#[test]
fn a_box_is_hoisted_from_below_only_past_a_static_one() {
    for (between, own, from_below) in [(Position::Relative, 0, false), (Position::Static, 1, true)] {
        let middle = container(Display::Flex, between, vec![fixed(65.0, Position::Absolute)]);
        let mut root = container(Display::Flex, Position::Relative, vec![middle]);
        root.recount();
        layout(&mut root);
        assert_eq!((root.hoisted().len(), root.hoists_from_below()), (own, from_below));
        assert!(!root.children[0].hoists_from_below());
    }
    // A child of its own is no such box.
    let mut root = container(Display::Flex, Position::Relative, vec![fixed(65.0, Position::Absolute)]);
    root.recount();
    layout(&mut root);
    assert_eq!((root.hoisted().len(), root.hoists_from_below()), (1, false));
}

#[test]
fn equal_relayout_answers_are_unchanged_on_each_miss_path() {
    use super::{RunStats, attr, compute, compute_missed, relayout};
    use crate::profile::{Cause, Frame, Op, wire};
    let mut results = Vec::new();
    for path in ["compute", "compute_missed", "boundary"] {
        let mut node = fixed(40., Position::Static);
        let input = taffy::LayoutInput {
            run_mode: taffy::RunMode::PerformLayout,
            ..taffy::LayoutInput::HIDDEN
        };
        let mut stats = RunStats::default();
        let mut frame = Frame::default();
        attr::begin(Cause::theme());
        compute(&mut node, input, None, &mut (), Schedule::default(), &mut stats);
        attr::take();
        wire::end_frame(&wire::FrameEnd::default(), &mut frame);
        node.invalidate();
        attr::begin(Cause::theme());
        match path {
            "boundary" => {
                node.input = Some(input);
                node.relayout = true;
                relayout(&mut node, &mut (), Schedule::default(), &mut stats);
            }
            "compute_missed" => {
                compute_missed(
                    &mut node,
                    super::Request::new(input, true),
                    &mut (),
                    Schedule::default(),
                    &mut stats,
                    &mut super::Reads::default(),
                );
            }
            _ => {
                compute(&mut node, input, None, &mut (), Schedule::default(), &mut stats);
            }
        }
        attr::take();
        wire::end_frame(&wire::FrameEnd::default(), &mut frame);
        let e = frame.entries.iter().find(|e| e.key.op == Op::LayoutRun).unwrap();
        results.push((path, e.count, e.unchanged));
    }
    assert_eq!(
        results,
        [("compute", 1, 1), ("compute_missed", 1, 1), ("boundary", 1, 1)]
    );
}

#[test]
fn seeded_layout_unchanged_matches_fresh_layout_diffs() {
    use super::{RunStats, attr, compute};
    use crate::profile::{Cause, Frame, Op, wire};

    let input = taffy::LayoutInput {
        run_mode: taffy::RunMode::PerformLayout,
        ..taffy::LayoutInput::HIDDEN
    };
    let run = |node: &mut BoxNode| {
        compute(
            node,
            input,
            None,
            &mut (),
            Schedule::default(),
            &mut RunStats::default(),
        )
    };
    let fresh = |width| run(&mut fixed(width, Position::Static));
    let mut width = 40.0;
    let mut live = fixed(width, Position::Static);
    let mut before = fresh(width);
    let mut frame = Frame::default();
    run(&mut live);
    for seed in 1_u32..=32 {
        if seed % 2 == 0 {
            width = f32::from(u8::try_from(seed.wrapping_mul(2_654_435_761) % 150).unwrap());
        }
        let after = fresh(width);
        live.style.size.width = length(width);
        live.invalidate();
        wire::end_frame(&wire::FrameEnd::default(), &mut frame);
        attr::begin(Cause::theme());
        assert_eq!(run(&mut live), after);
        drop(attr::Finish);
        wire::end_frame(&wire::FrameEnd::default(), &mut frame);
        let entry = frame.entries.iter().find(|e| e.key.op == Op::LayoutRun).unwrap();
        assert_eq!(entry.count, 1);
        assert_eq!(entry.unchanged, u32::from(before == after), "seed {seed}");
        before = after;
    }
}

fn same(a: &BoxNode, b: &BoxNode) -> bool {
    a.layout() == b.layout()
        && a.children.len() == b.children.len()
        && a.children.iter().zip(&b.children).all(|(a, b)| same(a, b))
}

fn check_edit(live: &mut BoxNode, model: Model, indexed: bool, width_changed: bool) -> bool {
    let wrapper = &mut live.children[0];
    let parent = &mut wrapper.children[0];
    let switching = &mut parent.children[0];
    let change = if width_changed {
        let leaf = &mut switching.children[0];
        leaf.style.size.width = length(model.width);
        let reach = leaf.settle(true, false, Change::None);
        settle(switching, 0, reach, indexed)
    } else {
        switching.style.position = model.position;
        switching.style.overflow = Point {
            x: model.overflow,
            y: model.overflow,
        };
        switching.settle(true, false, Change::None)
    };
    let change = settle(parent, 0, change, indexed);
    let change = settle(wrapper, 0, change, indexed);
    settle(live, 0, change, indexed);
    layout(live);
    let mut cold = model.build();
    layout(&mut cold);
    same(live, &cold)
}

#[test]
fn position_switch_with_positioned_descendant_updates_parent_membership() {
    for parent in [Display::Block, Display::Grid] {
        for indexed in [false, true] {
            let mut model = Model {
                parent,
                position: Position::Static,
                width: 300.0,
                overflow: Overflow::Visible,
            };
            let mut live = model.build();
            layout(&mut live);
            for position in [Position::Absolute, Position::Static, Position::Absolute] {
                model.position = position;
                assert!(
                    check_edit(&mut live, model, indexed, false),
                    "{parent:?} {indexed} {position:?}"
                );
                let size = if position == Position::Absolute {
                    (40.0, 20.0)
                } else {
                    (300.0, 40.0)
                };
                assert_eq!((live.layout().size.width, live.layout().size.height), size);
            }
        }
    }
}

#[test]
fn seeded_position_switches_and_overflow_match_cold_after_every_edit() {
    for seed in 1..=400 {
        let mut rng = crate::testing::Rng::new(seed);
        let mut model = Model {
            parent: if rng.below(2) == 0 {
                Display::Block
            } else {
                Display::Grid
            },
            position: Position::Static,
            width: 300.0,
            overflow: Overflow::Visible,
        };
        let mut live = model.build();
        layout(&mut live);
        for step in 0..12 {
            let kind = rng.below(3);
            match kind {
                0 => {
                    model.position = if model.position == Position::Static {
                        Position::Absolute
                    } else {
                        Position::Static
                    }
                }
                1 => {
                    model.overflow = if model.overflow == Overflow::Visible {
                        Overflow::Scroll
                    } else {
                        Overflow::Visible
                    }
                }
                _ => model.width = if rng.below(2) == 0 { 123.0 } else { 300.0 },
            }
            assert!(
                check_edit(&mut live, model, rng.below(2) == 0, kind == 2),
                "seed {seed} step {step}"
            );
        }
    }
}
