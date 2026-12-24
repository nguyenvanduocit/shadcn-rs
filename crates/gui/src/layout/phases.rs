//! ADR-0013's dirtiness per node and phase, end to end: a signal read in one
//! phase of one node redoes that phase of that node, and the passes after it
//! visit only the paths that lead to it.
//!
//! The cold check (`GUI_COLD_CHECK`) renders every instance again each
//! frame, which is work these tests count: each runs twice
//! ([`both_passes`]), measured with the check off, then with every frame
//! checked against one built cold and the counts left unasserted.

use crate::app::Scenario;
use crate::color::Color;
use crate::element::{IntoElement, div, text, text_bound};
use crate::prelude::*;
use crate::reactive::Signal;
#[cfg(debug_assertions)]
use crate::reactive::{self, Phase, RenderNode};
use crate::testing::both_passes;

/// A 50 x 50 grid of buttons, each lit on hover, as the stress `grid` scene.
fn grid(n: usize) -> crate::element::Element {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .children((0..n).map(|r| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Row)
                .children((0..n).map(move |c| {
                    let i = crate::interact::Interaction::new();
                    div()
                        .interaction(i)
                        .width(12.0)
                        .height(8.0)
                        .background(move || Color::hex(if i.hovered() { 0x18181b } else { 0xf4f4f5 }))
                        .on_click(|_| {})
                        .child(text(format!("{r},{c}")).text_size(4.0).line_height(6.0))
                }))
        }))
        .into_element()
}

#[test]
fn a_steady_frame_visits_nothing() {
    both_passes(|pass| {
        let mut s = Scenario::measuring(|| grid(50), 800, 600, 1.0).unwrap();
        pass.scenario(&mut s);
        s.settle().unwrap();
        s.frame("warm").unwrap();
        let r = s.frame("steady").unwrap();
        pass.measured(|| {
            assert_eq!(
                r.visits.resolved + r.visits.walked + r.visits.placed + r.visits.rebuilt,
                0,
                "{}",
                r.visits
            );
            assert_eq!(r.layout.calls, 0, "nothing is laid out");
            assert_eq!(r.paint.visited, 0, "the painter visits no node: {}", r.paint);
            assert_eq!(r.paint.recorded, 0);
            assert!(r.setups.is_empty());
        });
    });
}

#[test]
fn a_hover_visits_the_path_to_the_node_it_changed() {
    both_passes(|pass| {
        let mut s = Scenario::measuring(|| grid(50), 800, 600, 1.0).unwrap();
        pass.scenario(&mut s);
        s.settle().unwrap();
        s.hover(6.0, 4.0);
        s.settle().unwrap();
        s.take_reports();
        // From the button at row 0, column 0 to the one at row 30, column 20.
        s.hover(20.0 * 12.0 + 6.0, 30.0 * 8.0 + 4.0);
        let r = s.frame("moved").unwrap();
        pass.measured(|| {
            assert_eq!(
                r.visits.resolved, 2,
                "the button left and the button entered: {}",
                r.visits
            );
            assert!(r.visits.walked <= 8, "the paths to them (depth 3): {}", r.visits);
            assert!(r.visits.placed <= 4, "{}", r.visits);
            assert_eq!(r.visits.rebuilt, 0);
            assert_eq!(r.layout.misses, 0, "a colour lays out nothing");
            assert_eq!(r.paint.recorded, 2, "the two buttons record again: {}", r.paint);
            assert!(r.paint.visited <= 4, "and the painter visits them alone: {}", r.paint);
        });
    });
}

#[test]
fn a_paint_binding_records_its_chunk_alone() {
    both_passes(|pass| {
        let colour = Signal::new(Color::hex(0xf4f4f5));
        let mut s = Scenario::measuring(
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .children((0..40).map(move |i| {
                        let row = div().height(10.0).child(text(format!("row {i}")));
                        if i == 17 {
                            row.background(move || colour.get())
                        } else {
                            row
                        }
                    }))
                    .into_element()
            },
            300,
            500,
            1.0,
        )
        .unwrap();
        pass.scenario(&mut s);
        s.settle().unwrap();
        s.take_reports();
        s.act("colour", || colour.set(Color::hex(0x18181b)));
        let r = s.frame("coloured").unwrap();
        pass.measured(|| {
            assert!(r.setups.is_empty(), "no component sets up: {:?}", r.setups);
            assert_eq!(r.visits.resolved, 1, "the bound node alone resolves: {}", r.visits);
            assert!(r.visits.walked <= 2, "on the path to it: {}", r.visits);
            assert_eq!(r.visits.placed, 1, "{}", r.visits);
            assert_eq!(r.layout.misses, 0, "a colour lays out nothing");
            assert_eq!(r.paint.recorded, 1, "its chunk alone records: {}", r.paint);
            assert_eq!(r.paint.visited, 1, "and no clean subtree is walked: {}", r.paint);
        });
    });
}

/// A row of the list in the bound-content tests: row 17 holds `bound`.
fn rows_with(bound: impl Fn() -> crate::element::Element + 'static) -> crate::element::Element {
    let bound = std::rc::Rc::new(bound);
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .children((0..40).map(move |i| {
            let row = div().height(20.0);
            if i == 17 {
                row.child(bound())
            } else {
                row.child(text(format!("row {i}")))
            }
        }))
        .into_element()
}

#[test]
fn an_icon_stroke_binding_records_its_chunk_alone() {
    both_passes(|pass| {
        let width = Signal::new(2.0_f32);
        let mut s = Scenario::measuring(
            move || {
                rows_with(move || {
                    crate::element::icon(crate::icon::Icon::Check)
                        .stroke_width(move || width.get())
                        .into_element()
                })
            },
            300,
            900,
            1.0,
        )
        .unwrap();
        pass.scenario(&mut s);
        s.settle().unwrap();
        s.take_reports();
        s.act("stroke", || width.set(1.5));
        let r = s.frame("thinner").unwrap();
        pass.measured(|| {
            assert!(r.setups.is_empty(), "no component sets up: {:?}", r.setups);
            assert_eq!(r.visits.resolved, 1, "the icon alone resolves: {}", r.visits);
            assert_eq!(r.layout.misses, 0, "a stroke lays out nothing");
            assert_eq!(r.paint.recorded, 1, "its chunk alone records: {}", r.paint);
        });
        let strokes: Vec<f32> = s
            .pipeline()
            .frame()
            .walk()
            .filter_map(|n| match n.content {
                crate::layout::Content::Icon { stroke_width, .. } => Some(stroke_width),
                _ => None,
            })
            .collect();
        assert_eq!(strokes, [1.5]);
    });
}

#[test]
fn an_input_colour_binding_records_its_chunk_alone() {
    both_passes(|pass| {
        let colour = Signal::new(Color::hex(0x71717a));
        let field = crate::edit::TextField::new("");
        let mut s = Scenario::measuring(
            move || {
                rows_with(move || {
                    crate::element::text_input(&field)
                        .width(100.0)
                        .height(20.0)
                        .placeholder("search")
                        .placeholder_color(move || colour.get())
                        .selection_color(move || colour.get().opacity(0.3))
                        .into_element()
                })
            },
            300,
            900,
            1.0,
        )
        .unwrap();
        pass.scenario(&mut s);
        s.settle().unwrap();
        s.take_reports();
        s.act("colour", || colour.set(Color::hex(0x18181b)));
        let r = s.frame("coloured").unwrap();
        pass.measured(|| {
            assert!(r.setups.is_empty(), "no component sets up: {:?}", r.setups);
            assert_eq!(r.visits.resolved, 1, "the input alone resolves: {}", r.visits);
            assert_eq!(r.layout.misses, 0, "a colour lays out nothing");
            assert_eq!(r.paint.recorded, 1, "its chunk alone records: {}", r.paint);
        });
        let colours: Vec<(Color, Color)> = s
            .pipeline()
            .frame()
            .walk()
            .filter_map(|n| match &n.content {
                crate::layout::Content::Input {
                    placeholder_color,
                    selection_color,
                    ..
                } => Some((*placeholder_color, *selection_color)),
                _ => None,
            })
            .collect();
        assert_eq!(colours, [(Color::hex(0x18181b), Color::hex(0x18181b).opacity(0.3))]);
    });
}

/// A coloured word after "é", a wide character and a tab: its glyphs, and
/// no others, take its colour, and another colour is painted alone.
#[test]
fn line_colors_paint_without_layout() {
    use crate::{ColorRun, LineColors};
    use std::sync::Arc;

    both_passes(|pass| {
        let [own, red, green] = [0x18181b, 0xff0000, 0x00ff00].map(Color::hex);
        let lead = "é語\t";
        let of = move |color| {
            let end = |s: &str| u32::try_from(s.len()).unwrap();
            let runs = [(end(lead), own), (end(lead) + 3, color)].map(|(end, color)| ColorRun { end, color });
            Some(LineColors::new(vec![Arc::from([]), Arc::from(runs)]))
        };
        let colors = Signal::new(of(red));
        let field = crate::edit::TextField::new(format!("let\n{lead}let x"));
        let mut s = Scenario::measuring(
            move || {
                rows_with(move || {
                    crate::element::text_input(&field)
                        .multiline()
                        .width(200.0)
                        .height(60.0)
                        .text_color(own)
                        .line_colors(move || colors.get())
                        .into_element()
                })
            },
            300,
            900,
            1.0,
        )
        .unwrap();
        pass.scenario(&mut s);
        s.settle().unwrap();
        let painted = |s: &Scenario, color| {
            let mut text = crate::text::TextSystem::new();
            let scene = crate::paint::Painter::fresh(s.pipeline().frame(), &mut text, (300, 900), 1.0);
            let glyphs = scene.chunks.iter().flat_map(|c| c.display.items.iter());
            glyphs
                .filter(|item| matches!(item, crate::scene::Item::Glyph { color: c, .. } if *c == color))
                .count()
        };
        assert_eq!((painted(&s, red), painted(&s, green)), (3, 0));
        s.take_reports();
        s.act("colour", || colors.set(of(green)));
        let r = s.frame("coloured").unwrap();
        pass.measured(|| {
            assert!(r.setups.is_empty(), "no component sets up: {:?}", r.setups);
            assert_eq!(r.layout.misses, 0, "a colour lays out nothing");
            assert_eq!(r.shaped, 0, "a colour shapes nothing");
            assert_eq!(r.paint.recorded, 1, "its chunk alone records: {}", r.paint);
        });
        assert_eq!((painted(&s, red), painted(&s, green)), (0, 3));
    });
}

#[test]
fn a_layout_binding_lays_out_and_renders_nothing() {
    both_passes(|pass| {
        let width = Signal::new(40.0_f32);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .children((0..40).map(move |i| {
                        let row = div().height(10.0).child(text(format!("row {i}")));
                        if i == 17 { row.width(move || width.get()) } else { row }
                    }))
                    .into_element()
            },
            300,
            500,
            1.0,
        )
        .unwrap();
        pass.scenario(&mut s);
        s.settle().unwrap();
        s.take_reports();
        s.act("width", || width.set(80.0));
        let r = s.frame("wider").unwrap();
        pass.measured(|| {
            assert!(r.setups.is_empty(), "no component sets up: {:?}", r.setups);
            assert_eq!(r.visits.resolved, 1, "the bound node alone resolves: {}", r.visits);
            assert!(r.layout.misses > 0, "and is laid out again: {:?}", r.layout);
            assert!(r.visits.placed <= 3, "the node and what its size moves: {}", r.visits);
            assert!(r.paint.recorded <= 2, "{}", r.paint);
        });
        let node = s
            .pipeline()
            .frame()
            .walk()
            .find(|node| crate::inspect::find_text(std::slice::from_ref(*node), "row 17").is_some())
            .unwrap();
        let parent = node.parent.unwrap();
        assert_eq!(
            s.pipeline()
                .frame()
                .walk()
                .nth(parent)
                .expect("frame node")
                .bounds
                .width,
            80.0
        );
    });
}

/// Where each node that shows one of `names` is.
fn boxes(s: &Scenario, names: [&str; 3]) -> [(f32, f32); 3] {
    names.map(|name| {
        let frame = s.pipeline().frame();
        let node = frame
            .walk()
            .find(|n| crate::inspect::find_text(std::slice::from_ref(*n), name).is_some())
            .expect(name);
        (node.bounds.x, node.bounds.y)
    })
}

/// A thread of 40 answers with an out-of-flow box of its own at its bottom
/// right: an answer that grows places what it moves, not the thread again, and
/// that box follows the thread as it grows, takes another size and moves.
#[test]
fn a_box_that_grows_beside_one_out_of_flow_places_what_it_moves_alone() {
    both_passes(|pass| {
        let (answer, width, above) = (Signal::new(20.0_f32), Signal::new(200.0_f32), Signal::new(10.0_f32));
        let mut s = Scenario::measuring(
            move || {
                let rows = (0..40).map(move |i| {
                    let row = div()
                        .height(10.0)
                        .child(div().child(text(format!("row {i}")).line_height(8.0)));
                    if i == 39 { row.height(move || answer.get()) } else { row }
                });
                let pin = div()
                    .position(Position::Absolute)
                    .bottom(0.0)
                    .right(0.0)
                    .width(30.0)
                    .height(10.0)
                    .child(div().child(text("pin").line_height(8.0)));
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(div().height(move || above.get()))
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .flex_shrink(0.0)
                            .width(move || width.get())
                            .children(rows)
                            .child(pin),
                    )
                    .into_element()
            },
            300,
            500,
            1.0,
        )
        .unwrap();
        pass.scenario(&mut s);
        s.settle().unwrap();
        s.take_reports();
        let seen = ["row 0", "row 39", "pin"];
        assert_eq!(boxes(&s, seen), [(0.0, 10.0), (0.0, 400.0), (170.0, 410.0)]);
        s.act("answer", || answer.set(40.0));
        let r = s.frame("a longer answer").unwrap();
        pass.measured(|| {
            // The answer, the thread and what holds it, and the pinned box
            // with the two nodes in it.
            assert!(r.visits.placed <= 6, "{}", r.visits);
        });
        assert_eq!(boxes(&s, seen), [(0.0, 10.0), (0.0, 400.0), (170.0, 430.0)]);
        s.act("width", || width.set(250.0));
        s.frame("a wider thread").unwrap();
        assert_eq!(boxes(&s, seen), [(0.0, 10.0), (0.0, 400.0), (220.0, 430.0)]);
        s.act("above", || above.set(30.0));
        s.frame("a thread further down").unwrap();
        assert_eq!(boxes(&s, seen), [(0.0, 30.0), (0.0, 420.0), (220.0, 450.0)]);
    });
}

#[test]
fn accessibility_sends_and_reads_only_the_node_that_changed() {
    both_passes(|pass| {
        let label = Signal::new("row 17".to_owned());
        let mut s = Scenario::measuring(
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .children((0..200).map(move |i| {
                        let row = div().height(10.0).on_click(|_| {});
                        if i == 17 {
                            row.child(text_bound(move || label.get()))
                        } else {
                            row.child(text(format!("row {i}")))
                        }
                    }))
                    .into_element()
            },
            300,
            2400,
            1.0,
        )
        .unwrap();
        pass.scenario(&mut s);
        s.settle().unwrap();
        let whole = s.pipeline_mut().access_update(1.0, "page");
        assert!(whole.nodes.len() > 200);
        s.act("label", || label.set("row seventeen".to_owned()));
        s.frame("relabelled").unwrap();
        let update = s.pipeline_mut().access_update(1.0, "page");
        let stats = s.pipeline().access_stats();
        // The text node: its button is named by AccessKit from it, not by us.
        assert_eq!(update.nodes.len(), 1, "{:?}", update.nodes);
        pass.measured(|| {
            assert!(stats.visited <= 2, "the changed node alone is read: {stats:?}");
            assert!(!stats.full);
        });
        let steady = s.pipeline_mut().access_update(1.0, "page");
        assert!(steady.nodes.is_empty());
        let visited = s.pipeline().access_stats().visited;
        pass.measured(|| assert_eq!(visited, 0));
    });
}

#[test]
#[cfg(debug_assertions)]
fn a_signal_written_after_a_later_phase_read_it_is_reported() {
    let read_in_layout = Signal::labeled("read in layout", 0_u32);
    let read_in_paint = Signal::labeled("read in paint", 0_u32);
    // What a node's layout and paint subscriptions read (an untracked read
    // depends on nothing, so no write after it is late).
    let reader = RenderNode::new(|| {});
    drop(reactive::take_late_writes());
    reactive::begin_frame();
    reactive::in_phase(Phase::Layout, false, || reader.track(|| read_in_layout.get()));
    reactive::in_phase(Phase::Paint, false, || {
        let _ = reader.track(|| read_in_paint.get());
        read_in_paint.set(1);
    });
    assert!(
        reactive::take_late_writes().is_empty(),
        "a write in the phase that read it is not late"
    );
    reactive::in_phase(Phase::Paint, false, || read_in_layout.set(1));
    let late = reactive::take_late_writes();
    assert_eq!(late.len(), 1, "{late:?}");
    let l = &late[0];
    assert_eq!((l.read_in, l.written_in), (Phase::Layout, Phase::Paint));
    let message = l.to_string();
    assert!(message.contains("read in layout"), "it names the signal: {message}");
    assert!(message.contains("layout") && message.contains("paint"), "{message}");
    // A layout pass that settles (one more follows) may write what layout read.
    reactive::begin_frame();
    reactive::in_phase(Phase::Layout, true, || reader.track(|| read_in_layout.get()));
    reactive::in_phase(Phase::Layout, true, || read_in_layout.set(2));
    assert!(reactive::take_late_writes().is_empty());
    // The next frame starts afresh.
    reactive::begin_frame();
    reactive::in_phase(Phase::Paint, false, || read_in_layout.set(3));
    assert!(reactive::take_late_writes().is_empty());
    reader.dispose();
}

#[test]
#[cfg(debug_assertions)]
fn a_late_write_in_a_frame_shows_in_its_report() {
    both_passes(|pass| {
        let seen = Signal::labeled("seen width", 0.0_f32);
        let mut s = Scenario::measuring(
            move || div().width(move || 40.0 + seen.get()).height(10.0).into_element(),
            300,
            100,
            1.0,
        )
        .unwrap();
        pass.scenario(&mut s);
        s.settle().unwrap();
        s.take_reports();
        // Written while paint runs, after layout of this frame read it.
        let reader = RenderNode::new(|| {});
        reactive::begin_frame();
        reactive::in_phase(Phase::Layout, false, || reader.track(|| seen.get()));
        reactive::in_phase(Phase::Paint, false, || seen.set(4.0));
        reader.dispose();
        let r = s.frame("late").unwrap();
        assert_eq!(r.late.len(), 1, "{:?}", r.late);
        assert!(r.to_string().contains("seen width"), "{r}");
    });
}
