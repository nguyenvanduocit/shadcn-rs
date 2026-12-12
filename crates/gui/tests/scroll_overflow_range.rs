//! Issue 148. A fixed row hides its descendant's size from its parent's
//! layout algorithm. Its scroll range still follows every edit.
use gui::prelude::*;
use gui::{Scenario, ScrollHandle, Signal, div, text};

#[path = "common/scroll_permissions.rs"]
mod scroll_permissions;
use scroll_permissions::PERMISSIONS;

#[test]
fn scroll_inflow_permission_table_matches_chrome_computed_style_and_jumps() {
    let golden = include_str!("chrome_layout/engine/scroll_inflow.chrome");
    let rows: Vec<_> = golden.lines().filter_map(|l| l.strip_prefix("# permission ")).collect();
    assert_eq!(rows.len(), PERMISSIONS.len());
    let mut killed = 0;
    for ((x, y, user_x, user_y, program), row) in PERMISSIONS.into_iter().zip(rows) {
        let fields: Vec<_> = row.split('/').collect();
        let [sx, sy, cx, cy, dx, dy] = fields.as_slice() else {
            panic!("Chrome row {row}");
        };
        assert_eq!((*sx, *sy), (x, y));
        assert_eq!(
            (matches!(*cx, "scroll" | "auto"), matches!(*cy, "scroll" | "auto")),
            (user_x, user_y)
        );
        let end = if program { "50" } else { "0" };
        assert_eq!((*dx, *dy), (end, end));
        killed += usize::from((user_x, user_y) != (*dx != "0", *dy != "0"));
    }
    assert_eq!(killed, 9, "permission inferred from a reachable programmatic offset");
}

#[test]
fn scroll_inflow_typed_reverse_handles_reach_their_css_twins() {
    use gui::layout::lay::{Reverse, column, row};
    let markup = roxmltree::Document::parse(include_str!("chrome_layout/engine/scroll_inflow.html")).expect("fixture");
    let ranges = include_str!("chrome_layout/engine/scroll_inflow.chrome")
        .lines()
        .filter_map(|l| l.split_once(" scroll "));
    let mut twins = 0;
    for (shape, (_, range)) in markup
        .root_element()
        .children()
        .filter(roxmltree::Node::is_element)
        .zip(ranges)
    {
        let Some(axis) = shape.attribute("data-typed") else {
            continue;
        };
        let horizontal = axis == "row";
        let handle = ScrollHandle::new();
        let mut scene = Scenario::measuring(
            move || {
                let container = if horizontal {
                    row(|r| {
                        r.fixed(200., div().height(30.));
                    })
                } else {
                    column(|c| {
                        c.fixed(200., div().width(30.));
                    })
                };
                container
                    .reverse()
                    .width(100.)
                    .height(100.)
                    .overflow_x(Overflow::Scroll)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&handle)
            },
            100,
            100,
            1.,
        )
        .expect("typed twin");
        scene.settle().expect("layout");
        let (x, y) = range.split_once(' ').expect("range");
        let expected = (x.parse::<f32>().expect("x"), y.parse::<f32>().expect("y"));
        // The typed slot is 200 px at the end of a 100 px port. Its edges
        // in slot coordinates are -100 and +100. Drop the typed reversal
        // and the forward edge gives zero travel on that axis.
        let port: f32 = 100.;
        let slot: f32 = 200.;
        let start = port - slot;
        let end = start + slot;
        let travel = |reversed| {
            if reversed {
                (-start).max(0.)
            } else {
                (end - port).max(0.)
            }
        };
        let typed_model = |reversed| {
            if horizontal {
                (travel(reversed), 0.)
            } else {
                (0., travel(reversed))
            }
        };
        assert_eq!(typed_model(true), expected);
        assert_ne!(
            typed_model(false),
            expected,
            "the CSS twin must reject a missing typed origin"
        );
        assert_eq!(handle.layout().expect("handle").max, expected);
        scene.act("reach reversed end", || handle.scroll_to((-1000., -1000.)));
        scene.settle().expect("jump");
        assert_eq!(handle.offset(), (-expected.0, -expected.1));
        twins += 1;
    }
    assert_eq!(twins, 2);
}

// Public styles have three keywords. A specified clip computes to hidden
// beside a scroll container. The four visible/clip pairs publish no scroller.
fn gui_overflow(x: &str, y: &str, program: bool) -> Option<(Overflow, Overflow)> {
    let convert = |keyword| match keyword {
        "scroll" => Some(Overflow::Scroll),
        "hidden" => Some(Overflow::Hidden),
        "clip" if program => Some(Overflow::Hidden),
        "visible" | "clip" => Some(Overflow::Visible),
        _ => None,
    };
    Some((convert(x)?, convert(y)?))
}

#[test]
fn scroll_permission_table_controls_ui_wheels_and_handle_jumps() {
    for (x, y, ux, uy, program) in PERMISSIONS {
        let (ox, oy) = gui_overflow(x, y, program).expect("CSS overflow keywords");
        let h = ScrollHandle::new();
        let mut scene = Scenario::measuring(
            move || {
                div()
                    .width(100.)
                    .height(100.)
                    .overflow_x(ox)
                    .overflow_y(oy)
                    .track_scroll(&h)
                    .child(div().width(400.).height(400.).named("content"))
            },
            100,
            100,
            1.,
        )
        .expect("scene");
        scene.settle().expect("layout");
        scene.hover(10., 10.);
        let mut want = (0., 0.);
        for (dx, dy) in [(20., 0.), (0., 25.), (30., 35.)] {
            scene.send(gui::window::Input::Wheel { dx, dy });
            scene.settle().expect("wheel");
            if ux {
                want.0 += dx;
            }
            if uy {
                want.1 += dy;
            }
            assert_eq!(h.offset(), want, "wheel {dx},{dy} on {x}/{y}");
        }
        scene.act("jump beyond both edges", || h.scroll_to((500., 500.)));
        scene.settle().expect("jump");
        let content = scene
            .last()
            .walk()
            .find(|n| n.name == Some("content"))
            .expect("content");
        let bounds = gui::testing::window_bounds(scene.last(), content);
        let edge = if program { -300. } else { 0. };
        assert_eq!((bounds.x, bounds.y), (edge, edge), "jump on {x}/{y}");
    }
}

#[test]
fn scroll_permission_table_controls_selection_autoscroll() {
    use gui::window::Input;
    let content = "a long line of text that reaches well past the right edge of the field\n".repeat(24);
    for (x, y, ux, uy, program) in PERMISSIONS {
        let (ox, oy) = gui_overflow(x, y, program).expect("CSS overflow keywords");
        let field = gui::TextField::new(&content);
        let mut scene = Scenario::measuring(
            move || {
                // Native text fields scroll their own contents. For the four
                // non-container rows, select in a field that fits its contents
                // inside the ordinary overflowing box whose position we observe.
                let input = gui::text_input(&field).multiline().nowrap(true).named("field");
                if program {
                    div().child(input.width(100.).height(50.).overflow_x(ox).overflow_y(oy))
                } else {
                    div()
                        .width(100.)
                        .height(50.)
                        .overflow_x(ox)
                        .overflow_y(oy)
                        .child(input.width(1200.).height(1200.))
                }
            },
            300,
            200,
            1.,
        )
        .expect("selection scene");
        scene.settle().expect("layout");
        scene.act("focus at start", || {
            field.focus.focus();
            field.edit.update(|e| e.place(0, false));
        });
        scene.settle().expect("focus");
        scene.send(Input::PointerMoved { x: 5., y: 5. });
        scene.send(Input::MouseDown { x: 5., y: 5. });
        scene.send(Input::PointerMoved { x: 155., y: 95. });
        scene.settle().expect("selection");
        for _ in 0..3 {
            scene.wait(std::time::Duration::from_millis(50));
            scene.settle().expect("autoscroll");
        }
        let input = scene.last().walk().find(|n| n.name == Some("field")).expect("field");
        let scroll = input.scroll(gui::inspect::OUTSIDE).expect("native field");
        if program {
            assert!(scroll.max.0 > 0. && scroll.max.1 > 0., "field overflows both axes");
        }
        assert_eq!(
            (scroll.offset.0 > 0., scroll.offset.1 > 0.),
            (ux, uy),
            "drag on {x}/{y}: {:?}",
            scroll.offset
        );
        if !program {
            let bounds = gui::testing::window_bounds(scene.last(), input);
            assert_eq!((bounds.x, bounds.y), (0., 0.), "ordinary box on {x}/{y}");
        }
        scene.send(Input::MouseUp { x: 155., y: 95. });
    }
}

#[test]
fn scroll_permission_keeps_accessibility_reveal_on_a_hidden_axis() {
    let h = ScrollHandle::new();
    let mut scene = Scenario::measuring(
        move || {
            div()
                .width(100.)
                .height(100.)
                .overflow_x(Overflow::Hidden)
                .overflow_y(Overflow::Hidden)
                .track_scroll(&h)
                .child(div().height(350.))
                .child(div().height(50.).focusable().aria_label("last item"))
        },
        100,
        100,
        1.,
    )
    .expect("scene");
    scene.settle().expect("layout");
    let tree = gui::access::tree(
        scene.last(),
        gui::focus::focused(),
        1.,
        "scroll",
        &mut gui::text::TextSystem::new(),
    );
    let target = tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("last item"))
        .expect("accessible item")
        .0;
    scene.send(gui::window::Input::Act(accesskit::ActionRequest {
        action: accesskit::Action::ScrollIntoView,
        target_tree: accesskit::TreeId::ROOT,
        target_node: target,
        data: None,
    }));
    scene.settle().expect("reveal");
    assert_eq!(h.offset(), (0., 300.));
    assert_eq!(h.wheels(), 0);
}

#[test]
fn sideways_wheel_skips_a_hidden_axis_with_programmatic_range() {
    let handle = ScrollHandle::new();
    let mut scene = Scenario::measuring(
        move || {
            div()
                .width(200.)
                .height(100.)
                .overflow_x(Overflow::Hidden)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&handle)
                .child(div().width(100.).height(300.).child(div().width(500.).height(20.)))
        },
        200,
        100,
        1.,
    )
    .expect("scroll scene");
    scene.settle().expect("layout");
    assert_eq!(handle.layout().expect("range").max, (300., 200.));
    scene.hover(20., 10.);
    scene.send(gui::window::Input::Wheel { dx: 120., dy: 0. });
    scene.settle().expect("sideways wheel");
    assert_eq!(handle.offset(), (0., 0.));
    scene.act("jump on the hidden axis", || handle.scroll_to((42., 0.)));
    scene.settle().expect("jump");
    scene.send(gui::window::Input::Wheel { dx: 120., dy: 50. });
    scene.settle().expect("diagonal wheel");
    assert_eq!(handle.offset(), (42., 50.));
    scene.act("jump to the hidden end", || handle.scroll_to((500., 50.)));
    scene.settle().expect("jump");
    assert_eq!(handle.offset(), (300., 50.));
}

#[test]
fn hidden_axis_and_reverse_axis_reach_their_programmatic_ends() {
    let hidden = ScrollHandle::new();
    let reverse = ScrollHandle::new();
    let mut scene = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .width(200.)
                        .height(100.)
                        .overflow_x(Overflow::Hidden)
                        .overflow_y(Overflow::Scroll)
                        .track_scroll(&hidden)
                        .child(div().width(100.).height(300.).child(div().width(500.).height(20.))),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::ColumnReverse)
                        .width(100.)
                        .height(100.)
                        .overflow_y(Overflow::Scroll)
                        .track_scroll(&reverse)
                        .child(div().height(200.).flex_shrink(0.)),
                )
        },
        400,
        300,
        1.,
    )
    .expect("scroll scene");
    scene.settle().expect("layout");
    assert_eq!(hidden.layout().expect("hidden").max, (300., 200.));
    assert_eq!(reverse.layout().expect("reverse").max.1, 100.);
    scene.act("jump to the two reachable ends", || {
        hidden.scroll_to((500., 0.));
        reverse.scroll_to((0., -200.));
    });
    scene.settle().expect("jumps");
    assert_eq!(hidden.offset(), (300., 0.));
    assert_eq!(reverse.offset(), (0., -100.));
    scene.act("jump past the reverse origin", || reverse.scroll_to((0., 100.)));
    scene.settle().expect("clamp");
    assert_eq!(reverse.offset(), (0., 0.));
}

#[test]
fn scroll_inflow_rtl_row_reverse_reaches_the_physical_right_edge() {
    let handle = ScrollHandle::new();
    let mut scene = Scenario::measuring(
        move || {
            div()
                .width(100.)
                .height(100.)
                .direction(Direction::Rtl)
                .display(Display::Flex)
                .flex_direction(FlexDirection::RowReverse)
                .overflow_x(Overflow::Scroll)
                .track_scroll(&handle)
                .child(div().width(200.).flex_shrink(0.).named("wide"))
        },
        100,
        100,
        1.,
    )
    .expect("rtl scene");
    scene.settle().expect("layout");
    assert_eq!(handle.layout().expect("range").max.0, 100.);
    scene.act("scroll to the physical right edge", || handle.scroll_to((-200., 0.)));
    scene.settle().expect("scroll");
    assert_eq!(handle.offset().0, -100.);
    let child = scene.last().walk().find(|n| n.name == Some("wide")).expect("child");
    assert_eq!(gui::testing::window_bounds(scene.last(), child).right(), 100.);
}

#[test]
fn descendant_range_and_offset_follow_seeded_edits() {
    let width = Signal::new(300_u16);
    let handle = ScrollHandle::new();
    let mut scene = Scenario::measuring(
        move || {
            div().child(
                div()
                    .width(200.)
                    .height(100.)
                    .padding(10.)
                    .overflow_x(Overflow::Scroll)
                    .track_scroll(&handle)
                    .child(
                        div()
                            .width(100.)
                            .height(20.)
                            .child(text("Label").width(move || f32::from(width.get())).height(20.)),
                    ),
            )
        },
        400,
        200,
        1.,
    )
    .expect("scenario");
    let mut seed = 148_u16;
    let mut previous = 0.0_f32;
    for next in [300, 420, 250, 85].into_iter().chain((0..24).map(|_| {
        seed = seed.wrapping_mul(25173).wrapping_add(13849);
        seed % 600
    })) {
        scene.act("resize descendant", || width.set(next));
        scene.settle().expect("layout");
        // From the input boxes alone, the grandchild starts at x=10 and
        // the right edge of the viewport is x=200 (Chrome fixture 1).
        let expected = (10. + f32::from(next) - 200.).max(0.);
        assert_eq!(handle.layout().expect("scroll layout").max.0, expected);
        assert_eq!(handle.offset().0, previous.min(expected));
        scene.act("scroll to end", || handle.scroll_to((f32::MAX, 0.)));
        scene.settle().expect("scroll");
        assert_eq!(handle.offset().0, expected);
        previous = expected;
    }
}
