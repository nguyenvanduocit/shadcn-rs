//! Where the text of a single line input sits (D529): Blink's rule, held to what Chrome drew.

use crate::app::Scenario;
use crate::compositor::input_log::Told;
use crate::convert::usize_to_f32;
use crate::element::{Element, IntoElement, div, text_input};
use crate::style::{Align, Display, Position};
use crate::styled::Styled;
use crate::text::physical;
use crate::{Color, TextField};

/// How an input comes to its height.
#[derive(Clone, Copy, Debug)]
enum Tall {
    Auto,
    /// Its own `height`.
    Set(f32),
    /// Stretched by the box around it.
    Stretched(f32),
}
use Tall::{Auto, Set, Stretched};

type Case = (f32, f32, Tall);

const SCALES: [f32; 3] = [1.0, 1.5, 2.0];

/// Font size, line height, how tall; and the text's baseline in device pixels below the input's top in Chromium 145
/// started at each of [`SCALES`]. Inter, 4px padding above and below, no border.
const CHROME: &[(Case, [u32; 3])] = &[
    ((12.0, 16.0, Set(20.0)), [15, 22, 29]),
    ((12.0, 16.0, Set(28.0)), [19, 28, 37]),
    ((12.0, 16.0, Set(31.0)), [20, 30, 40]),
    ((12.0, 16.0, Set(32.0)), [21, 31, 41]),
    ((12.0, 16.0, Set(36.0)), [23, 34, 45]),
    ((12.0, 16.0, Auto), [16, 24, 32]),
    ((12.0, 16.0, Stretched(28.0)), [18, 27, 36]),
    ((12.0, 16.0, Stretched(31.0)), [20, 29, 39]),
    ((12.0, 16.0, Stretched(36.0)), [22, 33, 44]),
    ((14.0, 20.0, Set(20.0)), [15, 22, 30]),
    ((14.0, 20.0, Set(28.0)), [20, 29, 38]),
    ((14.0, 20.0, Set(31.0)), [21, 31, 41]),
    ((14.0, 20.0, Set(32.0)), [22, 32, 42]),
    ((14.0, 20.0, Set(36.0)), [24, 35, 46]),
    ((14.0, 20.0, Set(37.0)), [24, 35, 47]),
    ((14.0, 20.0, Set(40.0)), [26, 38, 50]),
    ((14.0, 20.0, Auto), [19, 28, 38]),
    ((14.0, 20.0, Stretched(20.0)), [15, 22, 30]),
    ((14.0, 20.0, Stretched(28.0)), [19, 28, 38]),
    ((14.0, 20.0, Stretched(32.0)), [21, 31, 42]),
    ((14.0, 20.0, Stretched(36.0)), [23, 34, 46]),
    ((14.0, 20.0, Stretched(37.0)), [24, 35, 47]),
    ((13.0, 19.5, Set(28.0)), [19, 28, 38]),
    ((13.0, 19.5, Set(36.0)), [23, 34, 46]),
    ((13.0, 19.5, Auto), [18, 27, 37]),
    ((13.0, 19.5, Stretched(36.0)), [22, 33, 46]),
    ((16.0, 24.0, Set(20.0)), [16, 23, 31]),
    ((16.0, 24.0, Set(32.0)), [22, 33, 44]),
    ((16.0, 24.0, Set(36.0)), [24, 36, 48]),
    ((16.0, 24.0, Set(40.0)), [26, 39, 52]),
    ((16.0, 24.0, Auto), [22, 32, 43]),
    ((16.0, 24.0, Stretched(40.0)), [26, 38, 51]),
    ((16.0, 16.0, Set(20.0)), [16, 24, 32]),
    ((16.0, 16.0, Set(36.0)), [24, 36, 48]),
    ((16.0, 16.0, Auto), [20, 29, 39]),
    ((16.0, 16.0, Stretched(33.0)), [23, 33, 45]),
];

/// Room for one input, in logical pixels: a whole number of device pixels at each of [`SCALES`].
const CELL: (f32, f32) = (60.0, 48.0);
const COLUMNS: usize = 6;
const SIDE: u32 = 400;

/// Where the cell of input `i` starts: clear of the window's edge, as [`physical`] is never zero.
fn cell(i: usize) -> (f32, f32) {
    (
        CELL.0 * usize_to_f32(i % COLUMNS) + 2.0,
        CELL.1 * usize_to_f32(i / COLUMNS) + 2.0,
    )
}

/// Each of `cases` in a cell of its own, `down` from the cell's top.
fn page(cases: &[Case], down: f32) -> Element {
    let mut page = div()
        .width(400.0)
        .height(400.0)
        .background(Color::WHITE)
        .text_color(Color::BLACK);
    for (i, &(size, line_height, tall)) in cases.iter().enumerate() {
        let input = text_input(&TextField::new("HHH"))
            .width(40.0)
            .padding_top(4.0)
            .padding_bottom(4.0)
            .text_size(size)
            .line_height(line_height);
        let (x, y) = cell(i);
        let cell = div()
            .position(Position::Absolute)
            .left(x)
            .top(y + down)
            .display(Display::Flex);
        page = page.child(match tall {
            Auto => cell.align_items(Align::Start).child(input),
            Set(h) => cell.align_items(Align::Start).child(input.height(h)),
            Stretched(h) => cell.height(h).child(input),
        });
    }
    page.into_element()
}

fn scenario(cases: Vec<Case>, down: f32, scale: f32) -> Scenario {
    let mut s = Scenario::measuring(move || page(&cases, down), SIDE, SIDE, scale).unwrap();
    s.settle().unwrap();
    s
}

/// The row below the last one with ink in each of `n` cells, from the input's top, in device pixels.
fn baselines(s: &mut Scenario, n: usize, down: f32, scale: f32) -> Vec<u32> {
    let shot = s.shot(false).unwrap();
    (0..n)
        .map(|i| {
            let (x, y) = cell(i);
            let (left, top) = (physical(x, scale), physical(y + down, scale));
            let dark =
                |y: u32| (left..left + physical(40.0, scale)).any(|x| shot.pixel(x, y).is_some_and(|p| p[0] < 128));
            (top..top + physical(44.0, scale))
                .rev()
                .find(|&y| dark(y))
                .map_or(0, |y| y + 1 - top)
        })
        .collect()
}

#[test]
fn an_inputs_text_sits_where_chrome_draws_it() {
    let cases: Vec<Case> = CHROME.iter().map(|c| c.0).collect();
    let mut wrong = Vec::new();
    for (at, scale) in SCALES.into_iter().enumerate() {
        for down in [0.0, 1.0 / scale, 2.0] {
            let mut s = scenario(cases.clone(), down, scale);
            for ((case, chrome), got) in CHROME.iter().zip(baselines(&mut s, cases.len(), down, scale)) {
                if got != chrome[at] {
                    wrong.push(format!(
                        "{case:?} at {scale}x, {down} down: {got}, Chrome {}",
                        chrome[at]
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn an_input_moved_to_a_screen_of_another_scale_places_its_text_again() {
    let cases = vec![
        (14.0, 20.0, Set(28.0)),
        (14.0, 20.0, Set(36.0)),
        (14.0, 20.0, Auto),
        (13.0, 13.0, Auto),
    ];
    let mut moved = scenario(cases.clone(), 0.0, 1.0);
    for scale in [2.0, 1.5, 1.0] {
        let side = physical(400.0, scale);
        moved
            .told(&Told::Resized {
                size: (side, side),
                scale,
            })
            .unwrap();
        moved.settle().unwrap();
        let mut fresh = scenario(cases.clone(), 0.0, scale);
        assert_eq!(
            baselines(&mut moved, cases.len(), 0.0, scale),
            baselines(&mut fresh, cases.len(), 0.0, scale),
            "at {scale}x"
        );
    }
}

#[test]
fn a_box_aligned_by_an_inputs_baseline_stands_on_its_text() {
    // An input and a text of its font side by side, in a flex row that aligns them by their baselines.
    for scale in SCALES {
        for tall in [Auto, Set(28.0), Set(36.0), Set(60.0)] {
            let page = move || {
                let input = text_input(&TextField::new("HHH")).width(40.0).padding(crate::Edges {
                    top: 4.0,
                    bottom: 4.0,
                    ..Default::default()
                });
                let input = match tall {
                    Set(h) => input.height(h),
                    _ => input,
                };
                div()
                    .width(400.0)
                    .height(400.0)
                    .background(Color::WHITE)
                    .text_color(Color::BLACK)
                    .text_size(14.0)
                    .line_height(20.0)
                    .display(Display::Flex)
                    .align_items(Align::Baseline)
                    .child(input)
                    .child(crate::element::text("HHH"))
            };
            let mut s = Scenario::measuring(page, SIDE, SIDE, scale).unwrap();
            s.settle().unwrap();
            let shot = s.shot(false).unwrap();
            let bottom = |from: f32, to: f32| {
                let dark = |y| (physical(from, scale)..physical(to, scale)).any(|x| shot.pixel(x, y).unwrap()[0] < 128);
                (0..physical(100.0, scale)).rev().find(|&y| dark(y)).unwrap()
            };
            let (input, beside) = (bottom(0.5, 39.0), bottom(41.0, 90.0));
            // Each rounds its own baseline to a whole pixel.
            assert!(
                input.abs_diff(beside) <= 1,
                "{tall:?} at {scale}x: {input} and {beside}"
            );
        }
    }
}

#[test]
fn an_inputs_baseline_a_hair_below_a_half_rounds_down() {
    // 36 63/64 px: Blink halves the free space to a layout unit below, so its baseline is 23 31/64 px.
    let cases = vec![(14.0, 20.0, Stretched(36.0 + 63.0 / 64.0))];
    let mut s = scenario(cases, 0.0, 1.0);
    assert_eq!(baselines(&mut s, 1, 0.0, 1.0), [23]);
}

/// The top and bottom of the caret's line in device pixels at 2x, below the top of a `height` tall 14px/20px input
/// with Chrome's 1px border and 4px padding, and how far it scrolls down.
fn caret(height: f32) -> (f32, f32, f32) {
    let page = move || {
        div().width(100.0).height(100.0).child(
            text_input(&TextField::new("HHH"))
                .height(height)
                .padding_top(5.0)
                .padding_bottom(5.0)
                .text_size(14.0)
                .line_height(20.0),
        )
    };
    let mut s = Scenario::measuring(page, 100, 100, 2.0).unwrap();
    s.settle().unwrap();
    let n = s
        .last()
        .walk()
        .find(|n| matches!(n.content, super::Content::Input { .. }))
        .unwrap()
        .clone();
    let super::Content::Input { text: t, .. } = &n.content else {
        unreachable!()
    };
    let outside = crate::inspect::OUTSIDE;
    let mut ts = crate::text::TextSystem::new();
    let it = super::input_text(&mut ts, "HHH", t, n.content_box(outside), false, true, (0.0, 0.0));
    let c = ts.caret("HHH", &it.t, it.width, 3);
    let top = it.origin.1 + c.y;
    let max = n.scroll(outside).map_or(0.0, |s| s.max.1);
    (top * 2.0, (top + c.height) * 2.0, max)
}

#[test]
fn an_inputs_caret_follows_its_line() {
    assert_eq!(caret(36.0), (19.0, 53.0, 0.0), "Chrome's rows");
    // No longer than the line, the height keeps it: taller than the content box, it is out of it by as much above as
    // below, and there is nothing to scroll.
    assert_eq!(caret(20.0), (0.0, 40.0, 0.0));
    assert_eq!(caret(21.0), (4.0, 38.0, 0.0));
}
