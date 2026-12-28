//! A board larger than a texture may be, scaled down until most of it
//! shows: its images, shadows and colour glyphs all paint, whichever of
//! them make its group one that a layer would hold.

use gui::prelude::*;
use gui::{Color, Div, ImageSource, Pixels, Scenario, Shadow, Signal, div, image, text};

type Outcome = Result<(), Box<dyn std::error::Error>>;

/// Past the largest texture of any adapter in use (16,384 pixels).
const SIDE: f32 = 40_000.0;

fn at(x: f32, y: f32, w: f32, h: f32) -> Div {
    div()
        .position(Position::Absolute)
        .left(px(x))
        .top(px(y))
        .width(px(w))
        .height(px(h))
}

/// A 200 pixel window over a board of [`SIDE`], scaled about its corner,
/// with `far` in its far corner's 8,000 pixels.
fn window(scale: impl Fn() -> f32 + 'static, far: Div) -> Div {
    div()
        .position(Position::Relative)
        .size(px(200.0))
        .overflow(Overflow::Hidden)
        .background(Color::WHITE)
        .child(
            // Of no size, so its scale is about its corner.
            at(0.0, 0.0, 0.0, 0.0)
                .scale(scale)
                // The board's corner, so its group reaches from one to the other.
                .child(at(0.0, 0.0, 2000.0, 2000.0).background(Color::BLACK))
                .child(far),
        )
}

fn picture(rgba: [u8; 4]) -> Result<ImageSource, &'static str> {
    ImageSource::from_rgba(1, 1, &rgba).ok_or("an image")
}

/// The whole board in the window: what shows of the far corner at its middle.
fn far_corner(far: Div) -> Result<[u8; 4], Box<dyn std::error::Error>> {
    let mut s = Scenario::measuring(move || window(|| 200.0 / SIDE, far), 200, 200, 1.0)?;
    s.settle()?;
    let shot = s.shot(false)?;
    assert_eq!(shot.pixel(5, 5), Some([0, 0, 0, 255]), "the near corner");
    shot.pixel(180, 180).ok_or_else(|| "a pixel".into())
}

#[test]
fn an_image_on_a_large_board_paints() -> Outcome {
    let red = picture([255, 0, 0, 255])?;
    let far = at(32_000.0, 32_000.0, 8000.0, 8000.0).child(image(red).size(px(8000.0)));
    assert_eq!(far_corner(far)?, [255, 0, 0, 255]);
    Ok(())
}

#[test]
fn a_shadow_on_a_large_board_paints() -> Outcome {
    let far = at(24_000.0, 24_000.0, 8000.0, 8000.0).shadow(Shadow::new(Color::BLACK).x(8000.0).y(8000.0).blur(400.0));
    assert_eq!(far_corner(far)?, [0, 0, 0, 255]);
    Ok(())
}

#[test]
fn a_colour_glyph_on_a_large_board_paints() -> Outcome {
    // One glyph of 1,000 pixels is five on the screen.
    let far = at(35_500.0, 35_500.0, 1200.0, 1200.0).child(text("😀").text_size(1000.0));
    let mut s = Scenario::measuring(move || window(|| 200.0 / SIDE, far), 200, 200, 1.0)?;
    s.settle()?;
    let shot = s.shot(false)?;
    assert!(coloured(&shot, 170), "a yellow face");
    Ok(())
}

/// Whether anything yellow shows past `from` across and down.
fn coloured(shot: &Pixels, from: u32) -> bool {
    (from..200)
        .flat_map(|y| (from..200).map(move |x| (x, y)))
        .filter_map(|(x, y)| shot.pixel(x, y))
        .any(|[r, _, b, _]| r > b.saturating_add(60))
}

/// Zoomed out past where a layer can hold what shows, and back in.
#[test]
fn a_zoom_across_the_limit_keeps_the_board_whole() -> Outcome {
    let red = picture([255, 0, 0, 255])?;
    let zoom = Signal::new(0.1_f32);
    let mut s = Scenario::measuring(
        move || {
            window(
                move || zoom.get(),
                at(1000.0, 0.0, 39_000.0, 40_000.0).child(image(red).size(px(39_000.0))),
            )
        },
        200,
        200,
        1.0,
    )?;
    for to in [0.1, 0.02, 0.005, 0.013, 0.012, 0.1] {
        s.act("zoom", || zoom.set(to));
        s.settle()?;
        let shot = s.shot(false)?;
        for corner in [30, 100, 170] {
            assert_eq!(
                shot.pixel(180, corner),
                Some([255, 0, 0, 255]),
                "at {to}, {corner} down"
            );
        }
    }
    Ok(())
}
