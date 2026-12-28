//! What lies far out under a scaled box paints where the scale puts it: a
//! clip or a scroll band above the scale is measured in another space than
//! the boxes below it, and must not cull them.

use gui::prelude::*;
use gui::{Color, Div, Scenario, Signal, div};

type Outcome = Result<(), Box<dyn std::error::Error>>;

fn at(x: f32, y: f32, w: f32, h: f32) -> Div {
    div()
        .position(Position::Absolute)
        .left(px(x))
        .top(px(y))
        .width(px(w))
        .height(px(h))
}

/// A 200 pixel window that clips, over a board scaled about its corner and
/// moved so that `far` across it shows in the window's middle.
fn window(far: f32, scale: impl Fn() -> f32 + Copy + 'static, board: Div) -> Div {
    div()
        .position(Position::Relative)
        .size(px(200.0))
        .overflow(Overflow::Hidden)
        .background(Color::WHITE)
        .child(
            at(0.0, 0.0, 0.0, 0.0)
                .translate_x(move || Calc::px(100.0 - far * scale()))
                .translate_y(100.0)
                .scale(scale)
                .child(board),
        )
}

/// Whether the middle of the window is red.
fn shows(s: &mut Scenario) -> Result<bool, Box<dyn std::error::Error>> {
    s.settle()?;
    let shot = s.shot(false)?;
    // Red, or red faded over the white window.
    Ok(shot
        .pixel(100, 100)
        .is_some_and(|[r, g, b, _]| r > 240 && g < 140 && b < 140))
}

fn dot(far: f32) -> Div {
    at(far - 40.0, -40.0, 80.0, 80.0).background(Color::hex(0xff_00_00))
}

#[test]
fn a_far_box_paints_under_a_scale() -> Outcome {
    for (far, scale) in [(8000.0, 0.38), (8000.0, 0.1), (-8000.0, 0.38), (900.0, 0.5)] {
        let mut s = Scenario::measuring(move || window(far, move || scale, dot(far)), 200, 200, 1.0)?;
        assert!(shows(&mut s)?, "{far} at {scale}");
    }
    Ok(())
}

#[test]
fn a_far_box_paints_as_the_scale_changes() -> Outcome {
    let zoom = Signal::new(1.0_f32);
    let mut s = Scenario::measuring(
        move || window(6000.0, move || zoom.get(), div().child(dot(6000.0)).child(dot(0.0))),
        200,
        200,
        1.0,
    )?;
    for to in [1.0, 0.5, 0.1, 1.0, 0.3] {
        s.act("zoom", || zoom.set(to));
        assert!(shows(&mut s)?, "at {to}");
    }
    Ok(())
}

/// What a scale holds is recorded once: another scale keeps its chunks.
#[test]
fn a_scale_to_another_records_nothing() -> Outcome {
    let zoom = Signal::new(0.5_f32);
    let mut s = Scenario::measuring(
        move || {
            div().size(px(200.0)).overflow(Overflow::Hidden).child(
                at(0.0, 0.0, 200.0, 200.0)
                    .scale(move || zoom.get())
                    .child(dot(9000.0))
                    .child(dot(100.0)),
            )
        },
        200,
        200,
        1.0,
    )?;
    s.settle()?;
    for to in [0.3, 0.02, 0.8] {
        s.take_reports();
        s.act("zoom", || zoom.set(to));
        s.settle()?;
        let recorded: usize = s.take_reports().iter().map(|r| r.paint.recorded).sum();
        assert_eq!(recorded, 0, "at {to}");
    }
    Ok(())
}

/// The compositor plays the scale: no paint comes between its frames.
#[test]
fn a_far_box_paints_while_a_scale_plays() -> Outcome {
    let zoom = Signal::new(1.0_f32);
    let far = 6000.0;
    let mut s = Scenario::measuring(
        move || {
            div()
                .position(Position::Relative)
                .size(px(200.0))
                .overflow(Overflow::Hidden)
                .background(Color::WHITE)
                .child(
                    at(0.0, 0.0, 0.0, 0.0)
                        .translate_x(move || Calc::px(100.0 - far * zoom.get()))
                        .translate_y(100.0)
                        .scale(move || zoom.get())
                        .transition(gui::Properties::TRANSFORM)
                        .duration_ms(400.0)
                        .child(dot(far)),
                )
        },
        200,
        200,
        1.0,
    )?;
    s.play_motion();
    assert!(shows(&mut s)?, "at rest");
    for to in [0.2, 1.0] {
        s.act("zoom", || zoom.set(to));
        for step in 0..6 {
            s.wait(std::time::Duration::from_millis(100));
            assert!(shows(&mut s)?, "step {step} on the way to {to}");
        }
    }
    Ok(())
}

/// A clip under the scale grows over what it did not reach before.
#[test]
fn a_clip_under_the_scale_grows() -> Outcome {
    let width = Signal::new(4000.0_f32);
    let mut s = Scenario::measuring(
        move || {
            let red = at(8960.0, 0.0, 80.0, 80.0).background(Color::hex(0xff_00_00));
            let clipper = at(0.0, -40.0, 0.0, 80.0)
                .width(move || px(width.get()))
                .overflow(Overflow::Hidden)
                .child(red);
            window(9000.0, || 0.38, clipper)
        },
        200,
        200,
        1.0,
    )?;
    assert!(!shows(&mut s)?, "clipped away");
    s.act("grow", || width.set(10_000.0));
    assert!(shows(&mut s)?, "grown over it");
    Ok(())
}

/// The same through a box that does not change, inside a clip that bounds
/// both, as another node comes: the frame is recorded in order.
#[test]
fn a_clip_under_the_scale_grows_as_a_node_comes() -> Outcome {
    let grown = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            let red = at(8960.0, 0.0, 80.0, 80.0).background(Color::hex(0xff_00_00));
            let clipper = at(0.0, -40.0, 0.0, 80.0)
                .width(move || px(if grown.get() { 10_000.0 } else { 4000.0 }))
                .overflow(Overflow::Hidden)
                .child(at(0.0, 0.0, 10.0, 10.0).child(red));
            let comes = gui::component::dynamic_view(
                move || grown.get(),
                |grown| match grown {
                    true => dot(300.0).into_element(),
                    false => div().display(Display::None).into_element(),
                },
            );
            window(9000.0, || 0.38, div().child(clipper).child(comes))
        },
        200,
        200,
        1.0,
    )?;
    assert!(!shows(&mut s)?, "clipped away");
    s.act("grow", || grown.set(true));
    assert!(shows(&mut s)?, "grown over it");
    Ok(())
}

/// A turn, and a scale above 1, move what they hold into the window too.
#[test]
fn a_far_box_paints_under_a_turn_and_a_zoom() -> Outcome {
    let board = |node: Div, x: f32, y: f32| {
        div()
            .position(Position::Relative)
            .size(px(200.0))
            .overflow(Overflow::Hidden)
            .background(Color::WHITE)
            .child(node.translate_x(x).translate_y(y).child(dot(8000.0)))
    };
    let corner = || at(0.0, 0.0, 0.0, 0.0);
    // Turned a quarter clockwise, 8000 across lies 8000 down.
    let mut s = Scenario::measuring(move || board(corner().rotate(90.0), 100.0, -7900.0), 200, 200, 1.0)?;
    assert!(shows(&mut s)?, "turned");
    let mut s = Scenario::measuring(move || board(corner().scale(3.0), -23900.0, 100.0), 200, 200, 1.0)?;
    assert!(shows(&mut s)?, "zoomed in");
    Ok(())
}

/// A clip under the same scale as what it clips still culls.
#[test]
fn a_clip_under_the_scale_culls() -> Outcome {
    let chunks = |beyond: f32| -> Result<usize, Box<dyn std::error::Error>> {
        let mut s = Scenario::measuring(
            move || {
                let clipper = at(8960.0, -40.0, 80.0, 80.0)
                    .overflow(Overflow::Hidden)
                    .child(at(0.0, 0.0, 80.0, 80.0).background(Color::hex(0xff_00_00)))
                    .child(at(beyond, 0.0, 80.0, 80.0).background(Color::BLACK));
                window(9000.0, || 0.38, clipper)
            },
            200,
            200,
            1.0,
        )?;
        assert!(shows(&mut s)?);
        Ok(s.take_reports().last().map_or(0, |r| r.paint.chunks))
    };
    assert_eq!(chunks(5000.0)? + 1, chunks(1000.0)?);
    Ok(())
}

#[test]
fn a_far_clipped_box_paints_under_a_scale() -> Outcome {
    for far in [900.0, 8000.0] {
        let clipped = move || {
            at(far - 40.0, -40.0, 80.0, 80.0)
                .overflow(Overflow::Hidden)
                .child(at(0.0, 0.0, 80.0, 80.0).background(Color::hex(0xff_00_00)))
        };
        for opacity in [1.0, 0.5] {
            let mut s = Scenario::measuring(
                move || {
                    // The box beside it makes a region of its own.
                    let beside = at(far + 60.0, -40.0, 20.0, 20.0).background(Color::BLACK);
                    window(far, || 0.4, div().opacity(opacity).child(clipped()).child(beside))
                },
                200,
                200,
                1.0,
            )?;
            assert!(shows(&mut s)?, "{far} at opacity {opacity}");
        }
    }
    Ok(())
}

#[test]
fn a_far_box_paints_under_a_scale_in_a_scroller() -> Outcome {
    let mut s = Scenario::measuring(
        || {
            div()
                .size(px(200.0))
                .overflow(Overflow::Scroll)
                .child(window(9000.0, || 0.38, dot(9000.0)))
                .child(div().height(px(900.0)))
        },
        200,
        200,
        1.0,
    )?;
    assert!(shows(&mut s)?);
    Ok(())
}

/// Its own scroller lies under the scale: a scroll band inside another.
#[test]
fn a_far_scroller_paints_under_a_scale_in_a_scroller() -> Outcome {
    let far = 9000.0;
    let mut s = Scenario::measuring(
        move || {
            let inner = at(far - 40.0, -40.0, 80.0, 80.0).overflow(Overflow::Scroll).child(
                div()
                    .width(px(80.0))
                    .height(px(400.0))
                    .background(Color::hex(0xff_00_00)),
            );
            div()
                .size(px(200.0))
                .overflow(Overflow::Scroll)
                .child(window(far, || 0.38, inner))
                .child(div().height(px(900.0)))
        },
        200,
        200,
        1.0,
    )?;
    assert!(shows(&mut s)?);
    Ok(())
}
