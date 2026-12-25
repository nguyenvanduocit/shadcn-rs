//! Seeded random element trees (ADR-0023), edited step by step: every frame
//! equals one built cold (ADR-0013), for every seed. `SEED=n ITERATIONS=1`
//! repeats one run; `ITERATIONS=200` searches wider.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a test's body, run on its own thread: a frame that fails is a failed test"
)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gui::testing::{RandomTree, Rng, Topology, run_seeded};
use gui::{Scenario, Signal};

/// A test thread's stack is 2 MB; a deep tree (48 nested boxes) needs more
/// in a debug build, so each seed runs on a thread with a main thread's 8 MB.
const STACK: usize = 8 << 20;

/// Trees a local run checks; `ITERATIONS` (the one knob of every seeded test,
/// `testing::seeds`) sets how many, and CI sets it higher.
const SEEDS: u64 = 16;

#[test]
fn random_trees_edited_by_seed_equal_a_cold_build_every_frame() {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(edit_random_trees)
        .expect("a thread")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}

#[test]
fn callback_bind_edits_match_a_cold_counter() {
    use gui::prelude::*;
    run_seeded(SEEDS, &[], |seed| {
        let mut rng = Rng::new(seed);
        check_getter_write_paths(&mut rng);
        for model_first in [false, true] {
            sibling_proposals_follow_the_live_value(model_first, &mut rng);
        }
        let value = Signal::new(20_u64);
        let mut s = Scenario::measuring(
            move || {
                gui::component::once::component(move || {
                    let model = gui::component::once::use_model(gui::Bind::<u64>::value(move || value.get()));
                    gui::text_bound(move || format!("n {:?}", model.get()))
                })
                .into_element()
            },
            200,
            80,
            1.0,
        )
        .expect("scenario");
        s.check_cold(true);
        s.settle().expect("initial frame");
        for _ in 0..12 {
            let expected = rng.next_u64();
            s.act("caller changes value", || value.set(expected));
            let frame = s.frame("caller change").expect("matches cold rebuild");
            assert!(frame.setups.is_empty());
            let wanted = format!("n Some({expected})");
            assert!(
                s.last().walk().any(|node| matches!(&node.content,
                gui::layout::Content::Text { content, .. } if content.as_ref() == wanted)),
                "seed {seed}: expected {wanted}"
            );
        }
    });
}

fn check_getter_write_paths(rng: &mut Rng) {
    let scope = gui::reactive::Scope::new();
    scope.run(|| {
        let shared = Signal::new(0_u64);
        let attempt = Signal::new(false);
        let model = gui::component::once::use_model(gui::Bind::<u64>::value(move || {
            if attempt.get() {
                shared.update(|n| *n = n.saturating_add(1));
            }
            shared.get()
        }));
        for _ in 0..6 {
            let expected = rng.next_u64() >> 1;
            shared.set(expected);
            attempt.set(true);
            let path = rng.next_u64() % 4;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match path {
                0 => {
                    let _read = model.get();
                }
                1 => {
                    let _read = model.get_untracked();
                }
                2 => model.set(expected),
                _ => model.update(|v| *v = v.saturating_add(1)),
            }));
            assert!(result.is_err());
            assert_eq!(shared.get(), expected);
            attempt.set(false);
            assert_eq!(model.get(), Some(expected));
        }
    });
    scope.dispose();
}

fn sibling_proposals_follow_the_live_value(model_first: bool, rng: &mut Rng) {
    use gui::component::once;
    use gui::prelude::*;

    let caller = Signal::new(10_i32);
    let proposal = Signal::new(0);
    let step = Signal::new(0);
    let counter = move |bind| {
        once::component(move || {
            let model = once::use_model(bind);
            gui::watch(
                move || step.get(),
                move |delta, _| model.update(|value: &mut i32| *value = value.saturating_add(*delta)),
            );
            gui::text_bound(move || format!("{:?}", model.get()))
        })
    };
    let mut s = Scenario::measuring(
        move || {
            let direct = counter(gui::Bind::model(caller));
            let controlled = counter(
                gui::Bind::<i32>::value(move || caller.get().saturating_mul(2)).on_change(move |v| proposal.set(v)),
            );
            if model_first {
                gui::div().child(direct).child(controlled).into_element()
            } else {
                gui::div().child(controlled).child(direct).into_element()
            }
        },
        200,
        80,
        1.0,
    )
    .expect("scenario");
    s.check_cold(true);
    s.settle().expect("mount both counters");
    let mut expected = 10_i32;
    for start in [1_i32, 11, 21, 31] {
        let delta = start.saturating_add(i32::from(rng.next_u64().to_le_bytes()[0] % 10));
        let base = if model_first {
            expected.saturating_add(delta)
        } else {
            expected
        };
        s.act("both sibling watches update", || step.set(delta));
        s.frame("siblings").expect("matches cold build");
        expected = expected.saturating_add(delta);
        assert_eq!(caller.get(), expected);
        assert_eq!(proposal.get(), base.saturating_mul(2).saturating_add(delta));
    }
}

fn edit_random_trees() {
    run_seeded(SEEDS, &[], |seed| {
        let tree = Signal::new(RandomTree::new(seed, 160, Topology::of_seed(seed)));
        let mut s = Scenario::measuring(move || RandomTree::mounted(tree), 800, 600, 1.0).expect("a scenario");
        s.check_cold(true);
        s.settle().expect("the first frame");
        s.act("toggle only the parent style", || {
            tree.with_untracked(RandomTree::toggle_parent_override)
        });
        let frame = s.frame("style resolve").expect("matches the cold build");
        assert!(
            frame.setups.is_empty(),
            "seed {seed}: a parent restyle rendered a component"
        );
        let rng = Rc::new(RefCell::new(Rng::new(seed)));
        let mut fonts = gui::text::TextSystem::new();
        for step in 0..12 {
            let r = Rc::clone(&rng);
            let mut what = String::new();
            s.act(format!("edit {step}"), || {
                tree.update(|t| what = t.mutate(&mut r.borrow_mut()));
            });
            s.settle()
                .unwrap_or_else(|e| panic!("seed {seed} step {step} ({what}): {e}"));
            assert!(
                matches_random_model(&s, tree, &mut fonts),
                "seed {seed} step {step} ({what})"
            );
        }
        let built = s.last().walk().len();
        assert!(built > 1, "seed {seed}: the tree was laid out");
    });
}

fn matches_random_model(scenario: &Scenario, tree: Signal<RandomTree>, fonts: &mut gui::text::TextSystem) -> bool {
    let fresh = gui::layout::layout(
        &tree.with_untracked(RandomTree::element),
        800.0,
        600.0,
        &gui::layout::UiState::default(),
        &mut gui::motion::Motion::default(),
        fonts,
    );
    same_tree(scenario.last(), &fresh)
}

/// Both frames show the same nodes in the same order, each in the same box
/// and under the same parent.
fn same_tree(live: &gui::layout::Frame, fresh: &gui::layout::Frame) -> bool {
    live.walk().len() == fresh.walk().len() && parents(live) == parents(fresh) && same_boxes(live, fresh)
}

fn same_boxes(live: &gui::layout::Frame, fresh: &gui::layout::Frame) -> bool {
    live.walk()
        .zip(fresh.walk())
        .all(|(a, b)| a.bounds(gui::inspect::OUTSIDE) == b.bounds(gui::inspect::OUTSIDE) && a.content == b.content)
}

/// Each node's parent by its place in paint order. `FrameNode::parent` is a
/// slot of its own frame: a live frame keeps its slots through edits, a fresh
/// one numbers them as it goes, so the numbers differ for equal trees.
fn parents(frame: &gui::layout::Frame) -> Vec<Option<usize>> {
    let places: BTreeMap<usize, usize> = frame
        .walk()
        .enumerate()
        .map(|(place, node)| (frame.index_of(node.id).expect("a node's slot"), place))
        .collect();
    frame
        .walk()
        .map(|node| {
            node.parent
                .map(|slot| *places.get(&slot).expect("a parent in the frame"))
        })
        .collect()
}

#[test]
fn random_tree_referee_rejects_a_node_under_the_wrong_parent() {
    use gui::prelude::*;
    let frame = |inside: bool| {
        let mut flat = gui::div().width(10.0).height(0.0);
        let leaf = gui::div().width(10.0).height(10.0);
        let mut outer = gui::div().width(10.0).height(10.0);
        if inside {
            flat = flat.child(leaf);
            outer = outer.child(flat);
        } else {
            outer = outer.child(flat).child(leaf);
        }
        gui::layout::layout(
            &gui::div().child(outer).into_element(),
            800.0,
            600.0,
            &gui::layout::UiState::default(),
            &mut gui::motion::Motion::default(),
            &mut gui::text::TextSystem::new(),
        )
    };
    let (beside, inside) = (frame(false), frame(true));
    assert!(same_tree(&beside, &frame(false)));
    assert!(same_boxes(&beside, &inside), "only the leaf's parent differs");
    assert!(!same_tree(&beside, &inside), "the leaf is under another parent");
}

#[test]
fn random_tree_referee_rejects_a_model_snapshotted_at_mount() {
    let tree = Signal::new(RandomTree::new(3, 16, Topology::Wide));
    let mut scenario = Scenario::measuring(
        move || RandomTree::mounted(Signal::new(tree.get_untracked())),
        800,
        600,
        1.0,
    )
    .expect("a scenario");
    scenario.settle().expect("mounted");
    let mut fonts = gui::text::TextSystem::new();
    assert!(matches_random_model(&scenario, tree, &mut fonts));
    let mut rng = Rng::new(3);
    for _ in 0..12 {
        tree.update(|model| {
            model.mutate(&mut rng);
        });
        scenario.settle().expect("settled");
        if !matches_random_model(&scenario, tree, &mut fonts) {
            return;
        }
    }
    panic!("seed 3: the independent model accepted every edit to a frozen live tree");
}

#[derive(Clone, Copy, Debug)]
enum ExitStyle {
    Fixed,
    Identity,
    Parent,
    Descendant,
    Layer,
    /// The exit inside an ordinary nested component: still the row's own
    /// element, so it holds the row (a component is not a block, D486).
    Component,
    Removed,
    BoundOnly,
    /// The exit inside a nested `show`'s branch: that block's, so it does
    /// not hold the row (D486).
    NestedShow,
    /// The same inside a layer the row declares (an open tooltip's shape).
    NestedLayer,
}

impl ExitStyle {
    /// Whether the row leaves in the frame it is removed: no exit of its own.
    fn ends_at_once(self) -> bool {
        matches!(
            self,
            Self::Removed | Self::BoundOnly | Self::NestedShow | Self::NestedLayer
        )
    }

    fn row(self, ms: f32) -> gui::Element {
        use gui::prelude::*;
        use gui::{Animation, Positioning, div};
        let fade = move |s: gui::Style| s.duration_ms(ms).exit_animation(Animation::exit().fade(0.0));
        let box_for = || div().named("fade").size(12.0).background(gui::Color::WHITE);
        match self {
            Self::Fixed => box_for()
                .duration_ms(ms)
                .exit_animation(Animation::exit().fade(0.0))
                .into_element(),
            Self::Identity => Self::Fixed.row(ms).restyle(|s| s),
            Self::Parent => box_for().into_element().restyle(fade),
            Self::Descendant => div().child(Self::Parent.row(ms)).into_element(),
            Self::Layer => div()
                .child(gui::deferred(Positioning::Fill, Self::Parent.row(ms)))
                .into_element(),
            Self::Component => div()
                .child(gui::component::once::component(move || Self::Parent.row(ms)))
                .into_element(),
            Self::NestedShow => div()
                .child(gui::component::show(|| true, move || Self::Parent.row(ms)))
                .into_element(),
            Self::NestedLayer => div()
                .child(gui::deferred(
                    Positioning::Fill,
                    gui::component::show(|| true, move || Self::Parent.row(ms)),
                ))
                .into_element(),
            Self::Removed => Self::Fixed.row(ms).restyle(|mut s| {
                s.motion = None;
                s
            }),
            Self::BoundOnly => box_for().height(|| 12.0).into_element(),
        }
    }
}

fn exercise_exit(style: ExitStyle, duration_ms: u16, revive: bool) -> Result<(), gui::ScenarioError> {
    use gui::prelude::*;
    use std::cell::Cell;
    use std::time::Duration;
    let shown = Signal::new(true);
    let ended = Rc::new(Cell::new(0usize));
    let count = ended.clone();
    let mut s = Scenario::measuring(
        move || {
            let count = count.clone();
            gui::div()
                .child(gui::component::show(
                    move || shown.get(),
                    move || {
                        let count = count.clone();
                        gui::component::on_unmounted(move || count.set(count.get().saturating_add(1)));
                        style.row(f32::from(duration_ms))
                    },
                ))
                .into_element()
        },
        100,
        100,
        1.0,
    )?;
    s.play_motion();
    s.settle()?;
    let row = |s: &Scenario| {
        s.last()
            .walk()
            .find(|n| n.name == Some("fade"))
            .map(|n| (n.id, n.moving.is_some()))
    };
    let id = row(&s).expect("mounted fade").0;
    s.act("hide", || shown.set(false));
    s.frame("first exit frame")?;
    if style.ends_at_once() {
        assert_eq!(ended.get(), 1, "{style:?}: no exit of its own");
        assert!(row(&s).is_none());
        return Ok(());
    }
    assert_eq!(ended.get(), 0, "{style:?}: exit owner");
    assert_eq!(row(&s), Some((id, true)), "{style:?}: compositor fade");
    let deadline = Duration::from_secs_f32(f32::from(duration_ms) / 1000.0);
    s.wait(deadline.saturating_sub(Duration::from_nanos(1)));
    s.settle()?;
    assert_eq!(ended.get(), 0, "{style:?}: whole fade");
    if revive {
        s.act("revive", || shown.set(true));
        s.settle()?;
        assert_eq!(row(&s).map(|r| r.0), Some(id));
    }
    s.wait(Duration::from_nanos(1));
    s.settle()?;
    assert_eq!(ended.get(), usize::from(!revive), "{style:?}: deadline");
    Ok(())
}

#[test]
fn parent_exit_owns_the_row_until_its_deadline() {
    exercise_exit(ExitStyle::Parent, 200, false).expect("exit");
}

#[test]
fn identity_restyle_preserves_the_fixed_fade() {
    for style in [ExitStyle::Fixed, ExitStyle::Identity] {
        exercise_exit(style, 200, false).expect("fade");
    }
}

#[test]
fn descendant_and_layer_exits_keep_the_row() {
    for style in [ExitStyle::Descendant, ExitStyle::Layer, ExitStyle::Component] {
        exercise_exit(style, 200, false).expect("nested fade");
    }
}

#[test]
fn a_nested_control_nodes_exit_does_not_hold_the_row() {
    for style in [ExitStyle::NestedShow, ExitStyle::NestedLayer] {
        exercise_exit(style, 200, false).expect("local exit");
    }
}

#[test]
fn opaque_rows_without_resolved_exits_end_in_the_removal_frame() {
    for style in [ExitStyle::Removed, ExitStyle::BoundOnly] {
        exercise_exit(style, 200, false).expect("removed");
    }
}

#[test]
fn cold_replays_the_pre_layer_style() {
    // The regular frame oracle checks the first fade and the revived node.
    exercise_exit(ExitStyle::Identity, 240, true).expect("revival");
}

#[test]
fn a_pending_row_can_revive_before_layout_reports() {
    use gui::prelude::*;
    let scope = gui::Scope::detached();
    scope.run(|| {
        let shown = Signal::new(true);
        let ended = Rc::new(std::cell::Cell::new(false));
        let count = ended.clone();
        let root = gui::component::Root::new(move || {
            let count = count.clone();
            gui::div()
                .child(gui::component::show(
                    move || shown.get(),
                    move || {
                        let count = count.clone();
                        gui::on_cleanup(move || count.set(true));
                        ExitStyle::Parent.row(200.0)
                    },
                ))
                .into_element()
        });
        root.resolve();
        shown.set(false);
        root.resolve();
        assert!(!ended.get());
        shown.set(true);
        root.resolve();
        assert!(!ended.get());
    });
    scope.dispose();
}

#[test]
fn queued_panicking_restyle_is_frozen_on_the_leaving_pass() -> Result<(), gui::ScenarioError> {
    use gui::prelude::*;
    let bad = Signal::new(false);
    let shown = Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            gui::div()
                .child(gui::component::show(
                    move || shown.get(),
                    move || {
                        ExitStyle::Parent.row(200.0).restyle(move |style| {
                            assert!(!bad.get(), "queued restyle ran while its owner leaves");
                            style
                        })
                    },
                ))
                .into_element()
        },
        100,
        100,
        1.0,
    )?;
    s.play_motion();
    s.settle()?;
    s.act("queue and hide", || {
        bad.set(true);
        shown.set(false);
    });
    assert_eq!(s.frame("exit")?.bindings, 0);
    assert!(s.last().walk().any(|n| n.name == Some("fade") && n.moving.is_some()));
    Ok(())
}

#[test]
fn a_held_restyle_panic_keeps_its_exit_through_leave_and_revival() -> Result<(), gui::ScenarioError> {
    use gui::prelude::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let bad = Signal::new(false);
    let shown = Signal::new(true);
    let mut scene = Scenario::measuring(
        move || {
            gui::div()
                .child(gui::component::show(
                    move || shown.get(),
                    move || {
                        gui::div()
                            .named("held")
                            .size(20.0)
                            .into_element()
                            .restyle(move |style| {
                                assert!(!bad.get(), "restyle fault");
                                style
                                    .duration_ms(200.0)
                                    .exit_animation(gui::Animation::exit().fade(0.0))
                            })
                    },
                ))
                .into_element()
        },
        100,
        100,
        1.0,
    )?;
    scene.play_motion();
    scene.settle()?;
    let id = scene.last().walk().find(|n| n.name == Some("held")).expect("row").id;
    scene.act("restyle fault", || bad.set(true));
    let fault = catch_unwind(AssertUnwindSafe(|| scene.settle())).expect_err("fault reached caller");
    assert_eq!(fault.downcast_ref::<&str>(), Some(&"restyle fault"));
    scene.act("leave", || shown.set(false));
    scene.settle()?;
    assert!(scene.last().walk().any(|n| n.id == id && n.moving.is_some()));
    scene.act("recover and revive", || {
        bad.set(false);
        shown.set(true);
    });
    scene.settle()?;
    assert!(scene.last().walk().any(|n| n.id == id && n.moving.is_none()));
    Ok(())
}

#[test]
fn shared_child_placements_keep_their_own_exit_deadlines() -> Result<(), gui::ScenarioError> {
    use gui::prelude::*;
    use std::time::Duration;
    let duration = Signal::new(100.0_f32);
    let shared = gui::div().named("shared").size(12.0).into_element().restyle(move |s| {
        s.duration_ms(duration.get())
            .exit_animation(gui::Animation::exit().fade(0.0))
    });
    let shown = [Signal::new(true), Signal::new(true)];
    let ended = Rc::new(std::cell::Cell::new([false; 2]));
    let record = ended.clone();
    let mut s = Scenario::measuring(
        move || {
            gui::div()
                .children(shown.into_iter().enumerate().map(|(index, visible)| {
                    let shared = shared.clone();
                    let record = record.clone();
                    gui::component::show(
                        move || visible.get(),
                        move || {
                            let record = record.clone();
                            gui::on_cleanup(move || {
                                let mut ends = record.get();
                                if let Some(v) = ends.get_mut(index) {
                                    *v = true;
                                }
                                record.set(ends);
                            });
                            gui::div().child(shared.clone())
                        },
                    )
                }))
                .into_element()
        },
        100,
        100,
        1.0,
    )?;
    s.play_motion();
    s.settle()?;
    let [first, second] = shown;
    s.act("freeze the first placement", || first.set(false));
    s.settle()?;
    s.act("extend the active placement", || duration.set(240.0));
    s.settle()?;
    s.act("freeze the second placement", || second.set(false));
    s.settle()?;
    assert_eq!(ended.get(), [false, false]);
    s.wait(Duration::from_millis(101));
    s.settle()?;
    assert_eq!(ended.get(), [true, false]);
    s.wait(Duration::from_millis(140));
    s.settle()?;
    assert_eq!(ended.get(), [true, true]);
    Ok(())
}

#[test]
fn generated_exit_rows_match_lifetime_and_compositor_referees() {
    run_seeded(SEEDS, &[], |seed| {
        let mut rng = Rng::new(seed);
        let mut styles = [
            ExitStyle::Fixed,
            ExitStyle::Identity,
            ExitStyle::Parent,
            ExitStyle::Descendant,
            ExitStyle::Layer,
            ExitStyle::Component,
            ExitStyle::Removed,
            ExitStyle::BoundOnly,
            ExitStyle::NestedShow,
            ExitStyle::NestedLayer,
        ];
        for i in (1..styles.len()).rev() {
            styles.swap(i, rng.index(i.saturating_add(1)));
        }
        for style in styles {
            exercise_exit(
                style,
                100_u16.saturating_add(u16::try_from(rng.below(400)).expect("bounded")),
                rng.chance(0.5),
            )
            .expect("generated exit");
        }
    });
}
