//! What is selected looks as the system's own text does (ADR-0059): lines it
//! goes on past are filled to the edge, so are blank lines and the space
//! between paragraphs, and it is grey in a window without the keyboard. Read
//! off the pixels, of text in an area and of an input alike.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;

use gui::prelude::*;
use gui::{
    Color, Div, Element, Scenario, SelectionArea, SelectionGroup, Signal, TextField, TextMark, TextRange, div, text,
    text_input,
};

const WIDTH: u32 = 300;
const HEIGHT: u32 = 300;
/// Beside every line's text, inside its box.
const EDGE: u32 = 290;
const LINE: f32 = 20.0;
const LINES: &str = "one\n\ntwo words";

/// What is painted at a place.
#[derive(Debug, PartialEq)]
enum Seen {
    Nothing,
    Blue,
    Grey,
}

fn seen(s: &mut Scenario, x: u32, y: u32) -> Seen {
    s.settle().expect("settled");
    let [r, _, b, _] = s.shot(false).expect("a shot").pixel(x, y).expect("in the window");
    match (r, b) {
        (255, 255) => Seen::Nothing,
        (r, b) if b.abs_diff(r) < 4 => Seen::Grey,
        _ => Seen::Blue,
    }
}

fn scenario(page: impl Fn() -> Element + 'static) -> Scenario {
    scaled(14.0, LineHeight::Px(LINE), 1.0, page)
}

/// `page` with text of `size` in lines of `line`, on a screen of `scale`.
fn scaled(size: f32, line: LineHeight, scale: f32, page: impl Fn() -> Element + 'static) -> Scenario {
    let page = Rc::new(page);
    let mut s = Scenario::measuring(
        move || {
            let page = Rc::clone(&page);
            gui::component::once::component(move || {
                div()
                    .size(pct(100.0))
                    .background(Color::WHITE)
                    .text_color(Color::BLACK)
                    .text_size(size)
                    .line_height(line)
                    .child(page())
            })
            .into_element()
        },
        WIDTH,
        HEIGHT,
        scale,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    s
}

/// The same lines in an area and in an input.
fn both() -> [Scenario; 2] {
    [
        scenario(|| {
            let area = SelectionArea::new();
            div().selection_area(&area).child(text(LINES)).into_element()
        }),
        scenario(|| {
            text_input(&TextField::new(LINES))
                .multiline()
                .width(pct(100.0))
                .height(100.0)
                .into_element()
        }),
    ]
}

#[test]
fn lines_it_goes_on_past_are_filled_to_the_edge() {
    for mut s in both() {
        // From inside the first line to inside the third.
        s.drag((12.0, 10.0), (20.0, 50.0));
        assert_eq!(seen(&mut s, EDGE, 10), Seen::Blue, "the first line");
        assert_eq!(seen(&mut s, 2, 30), Seen::Blue, "the blank line");
        assert_eq!(seen(&mut s, EDGE, 30), Seen::Blue, "all of it");
        assert_eq!(seen(&mut s, 2, 42), Seen::Blue, "the third line's start");
        assert_eq!(seen(&mut s, EDGE, 50), Seen::Nothing, "it ends in the third");
        // Within one line, only what is selected.
        s.drag((2.0, 50.0), (40.0, 50.0));
        assert_eq!(seen(&mut s, 2, 42), Seen::Blue);
        assert_eq!(seen(&mut s, EDGE, 50), Seen::Nothing);
    }
}

#[test]
fn a_line_break_alone_shows() {
    for mut s in both() {
        // From the end of the first line to the blank one.
        s.drag((200.0, 10.0), (2.0, 30.0));
        assert_eq!(seen(&mut s, EDGE, 10), Seen::Blue, "the line break");
        assert_eq!(seen(&mut s, 2, 2), Seen::Nothing, "none of its text");
        assert_eq!(seen(&mut s, EDGE, 30), Seen::Nothing, "not the break after");
    }
}

#[test]
fn it_is_grey_in_a_window_without_the_keyboard() {
    for mut s in both() {
        s.drag((12.0, 10.0), (20.0, 50.0));
        assert_eq!(seen(&mut s, EDGE, 10), Seen::Blue);
        s.set_window_active(false);
        assert_eq!(seen(&mut s, EDGE, 10), Seen::Grey);
        s.set_window_active(true);
        assert_eq!(seen(&mut s, EDGE, 10), Seen::Blue);
    }
}

#[test]
fn an_input_draws_no_caret_beside_what_is_selected() {
    let mut s = scenario(|| {
        text_input(&TextField::new("xx xx"))
            .width(pct(100.0))
            .height(LINE)
            .into_element()
    });
    // A letter this low has no stem as tall as the caret.
    let caret = |s: &mut Scenario| {
        s.settle().expect("settled");
        let shot = s.shot(false).expect("a shot");
        let dark = |x, y| {
            shot.pixel(x, y)
                .is_some_and(|[r, _, b, _]| b < 200 && b.abs_diff(r) < 40)
        };
        (0..WIDTH).any(|x| (5..15).all(|y| dark(x, y)))
    };
    s.click(200.0, 10.0);
    assert!(caret(&mut s));
    s.drag((200.0, 10.0), (2.0, 10.0));
    assert!(!caret(&mut s));
    // Elsewhere: no second press of a double click.
    s.click(100.0, 10.0);
    assert!(caret(&mut s), "and back");
}

#[test]
fn an_input_and_an_area_have_one_colour_and_one_selection_at_a_time() {
    let mut s = scenario(|| {
        let area = SelectionArea::new();
        div()
            .size(pct(100.0))
            .background(Color::BLACK)
            .text_color(Color::WHITE)
            .child(div().selection_area(&area).child(text(LINES)))
            .child(
                text_input(&TextField::new(LINES))
                    .multiline()
                    .width(pct(100.0))
                    .height(100.0),
            )
            .into_element()
    });
    let pixel = |s: &mut Scenario, y| {
        s.settle().expect("settled");
        let shot = s.shot(false).expect("a shot");
        shot.pixel(EDGE, y).expect("in the window")
    };
    let black = pixel(&mut s, 10);
    s.drag((12.0, 10.0), (20.0, 50.0));
    let (area, input) = (pixel(&mut s, 10), pixel(&mut s, 70));
    assert_ne!(area, black);
    assert_eq!(input, black);
    s.drag((12.0, 70.0), (20.0, 110.0));
    assert_eq!(pixel(&mut s, 10), black, "a press in an input ends the area's");
    assert_eq!(pixel(&mut s, 70), area, "in the colour the area had");
    s.drag((12.0, 10.0), (20.0, 50.0));
    assert_eq!(pixel(&mut s, 70), black, "and the other way");
    assert_eq!(pixel(&mut s, 10), area);
    s.secondary_click(12.0, 70.0);
    assert_eq!(pixel(&mut s, 10), black, "a right click too");
}

/// Two paragraphs of one group with a space of `gap` between them, and one
/// of another group as far below.
fn paragraphs(gap: &Rc<Cell<Option<Signal<f32>>>>) -> Scenario {
    let give = Rc::clone(gap);
    scenario(move || {
        let area = SelectionArea::new();
        let gap = Signal::new(20.0);
        give.set(Some(gap));
        let space = || div().height(move || px(gap.get()));
        div()
            .selection_area(&area)
            .height(100.0)
            .overflow_y(Overflow::Scroll)
            .child(
                div()
                    .selection_group(SelectionGroup::new(1_u64))
                    .child(text("first paragraph"))
                    .child(space())
                    .child(text("second paragraph")),
            )
            .child(space())
            .child(
                div()
                    .selection_group(SelectionGroup::new(2_u64))
                    .child(text("another message")),
            )
            .child(div().height(200.0))
            .into_element()
    })
}

#[test]
fn the_space_between_paragraphs_of_one_group_is_filled() {
    let gap = Rc::default();
    let mut s = paragraphs(&gap);
    s.drag((12.0, 10.0), (20.0, 90.0));
    assert_eq!(seen(&mut s, EDGE, 30), Seen::Blue, "between two paragraphs");
    assert_eq!(seen(&mut s, EDGE, 21), Seen::Blue, "from the first");
    assert_eq!(seen(&mut s, EDGE, 39), Seen::Blue, "to the second");
    assert_eq!(seen(&mut s, EDGE, 50), Seen::Blue, "the second");
    assert_eq!(seen(&mut s, EDGE, 70), Seen::Nothing, "between two groups");
    // It is filled still once the paragraphs lie further apart.
    let gap = gap.take().expect("made");
    s.act("apart", || gap.set(40.0));
    assert_eq!(seen(&mut s, EDGE, 55), Seen::Blue);
    assert_eq!(seen(&mut s, EDGE, 90), Seen::Nothing);
}

#[test]
fn the_space_shows_with_the_paragraph_above_it_scrolled_away() {
    let gap = Rc::default();
    let mut s = paragraphs(&gap);
    s.drag((12.0, 10.0), (20.0, 50.0));
    assert!(s.wheel(28.0), "it scrolled");
    assert_eq!(seen(&mut s, EDGE, 6), Seen::Blue);
}

/// `block` 10 below a paragraph and 10 above another, all in one group.
fn between(block: impl Fn() -> Div + 'static) -> Scenario {
    scenario(move || {
        let area = SelectionArea::new();
        div()
            .selection_area(&area)
            .selection_group(SelectionGroup::new(1_u64))
            .child(text("before it"))
            .child(div().height(10.0))
            .child(block())
            .child(div().height(10.0))
            .child(text("after it"))
            .into_element()
    })
}

#[test]
fn a_table_is_filled_line_by_line_alike_in_each_column() {
    let cell = |words: &'static str| div().flex_grow(1.0).flex_basis(0.0).padding(10.0).child(text(words));
    let row = move |a, b| div().display(Display::Flex).child(cell(a)).child(cell(b));
    let mut s = between(move || {
        div()
            .border(1.0)
            .border_color(Color::BLACK)
            .child(row("profile", "time"))
            .child(row("dev", "6 m").border_top(1.0).border_color(Color::BLACK))
    });
    s.drag((12.0, 10.0), (20.0, 133.0));
    // Beside the words of each column, inside the cell's text.
    for x in [130, 280] {
        assert_eq!(seen(&mut s, x, 51), Seen::Blue, "the first row at {x}");
        assert_eq!(seen(&mut s, x, 92), Seen::Blue, "the second at {x}");
        assert_eq!(seen(&mut s, x, 66), Seen::Nothing, "below the first row's words at {x}");
        assert_eq!(seen(&mut s, x, 107), Seen::Nothing, "below the second's at {x}");
        assert_eq!(seen(&mut s, x, 25), Seen::Nothing, "above the table at {x}");
        assert_eq!(seen(&mut s, x, 118), Seen::Nothing, "below it at {x}");
    }
    assert_eq!(seen(&mut s, EDGE, 10), Seen::Blue, "the line above");
}

#[test]
fn a_code_block_is_filled_from_its_first_line_to_its_last() {
    let mut s = between(|| {
        div()
            .background(Color::WHITE)
            .padding(10.0)
            .child(text("let a = 1;"))
            .child(div().height(4.0))
            .child(text("let b = 2;"))
    });
    s.drag((12.0, 10.0), (20.0, 114.0));
    for (y, what) in [(25, "above it"), (35, "its top"), (89, "its bottom"), (99, "below it")] {
        assert_eq!(seen(&mut s, 280, y), Seen::Nothing, "{what}");
    }
    for (y, what) in [(50, "a line"), (62, "between its lines"), (74, "the next")] {
        assert_eq!(seen(&mut s, 280, y), Seen::Blue, "{what}");
    }
}

#[test]
fn a_quote_is_filled_inside_its_bar_alone() {
    let mut s = between(|| {
        div()
            .border_left(2.0)
            .border_color(Color::BLACK)
            .padding_left(12.0)
            .child(text("the first"))
            .child(div().height(10.0))
            .child(text("the second"))
    });
    s.drag((12.0, 10.0), (20.0, 100.0));
    assert_eq!(seen(&mut s, EDGE, 25), Seen::Nothing, "above it");
    assert_eq!(seen(&mut s, EDGE, 55), Seen::Blue, "between its paragraphs");
    assert_eq!(seen(&mut s, EDGE, 85), Seen::Nothing, "below it");
}

#[test]
fn a_list_is_filled_as_paragraphs_are() {
    // The marker is text of its own beside the item's.
    let item = |marker: &'static str, words: &'static str| {
        div()
            .display(Display::Flex)
            .child(text(marker))
            .child(div().flex_grow(1.0).child(text(words)))
    };
    let mut s = between(move || {
        div()
            .child(item("1.", "the first"))
            .child(div().height(10.0))
            .child(item("2.", "the second"))
    });
    s.drag((12.0, 10.0), (20.0, 100.0));
    for (y, what) in [(25, "above it"), (55, "between its items"), (85, "below it")] {
        assert_eq!(seen(&mut s, EDGE, y), Seen::Blue, "{what}");
    }
}

#[test]
fn a_box_that_paints_or_clips_keeps_the_space_around_its_text() {
    type Way = (&'static str, fn(Div) -> Div, Seen);
    fn plain(color: Color) -> LinearGradient {
        let (color, at) = (StopColor::Color(color), Calc::px(0.0));
        LinearGradient::new(0.0, [Stop { color, at }].into())
    }
    let ways: [Way; 15] = [
        ("nothing", |d| d, Seen::Blue),
        ("a clear background", |d| d.background(Color::TRANSPARENT), Seen::Blue),
        ("a border of no colour", |d| d.border(1.0), Seen::Blue),
        ("a border of no width", |d| d.border_color(Color::BLACK), Seen::Blue),
        ("a background", |d| d.background(Color::WHITE), Seen::Nothing),
        (
            "a border",
            |d| d.border_left(1.0).border_color(Color::BLACK),
            Seen::Nothing,
        ),
        (
            "an edge bar",
            |d| d.edge_bar(EdgeBar::new(gui::Side::Left, 2.0, Color::BLACK)),
            Seen::Nothing,
        ),
        ("an image", |d| d.background_image(plain(Color::WHITE)), Seen::Nothing),
        (
            "a clear image",
            |d| d.background_image(plain(Color::TRANSPARENT)),
            Seen::Blue,
        ),
        (
            "an image of no stops",
            |d| d.background_image(LinearGradient::new(0.0, [].into())),
            Seen::Blue,
        ),
        (
            "an inset layer",
            |d| d.inset_layer(InsetLayer::default().background(Some(Color::WHITE))),
            Seen::Nothing,
        ),
        (
            "a border over it",
            |d| d.overlay_border(OverlayBorder::default().width(1.0).color(Color::BLACK)),
            Seen::Nothing,
        ),
        ("a ring", |d| d.ring(Ring::outline(1.0, Color::BLACK)), Seen::Nothing),
        (
            "a shadow",
            |d| d.shadow(Shadow::new(Color::BLACK).x(-2.0)),
            Seen::Nothing,
        ),
        ("a clip", |d| d.overflow(Overflow::Hidden), Seen::Nothing),
    ];
    for (what, way, there) in ways {
        let mut s = between(move || way(div().padding_y(10.0)).child(text("in it")));
        s.drag((12.0, 10.0), (20.0, 90.0));
        assert_eq!(seen(&mut s, 200, 50), Seen::Blue, "{what}: its text");
        // Above the box, inside it on each side of its text, and below it.
        for y in [25, 35, 66, 76] {
            assert_eq!(seen(&mut s, 200, y), there, "{what}: at {y}");
        }
    }
}

#[test]
fn a_box_painted_while_its_text_is_selected_takes_the_space_back() {
    let on: Rc<Cell<Option<Signal<bool>>>> = Rc::default();
    let give = Rc::clone(&on);
    let mut s = between(move || {
        let on = Signal::new(false);
        give.set(Some(on));
        div()
            .padding_y(10.0)
            .background(move || on.get().then_some(Color::WHITE))
            .child(text("in it"))
    });
    let on = on.take().expect("made");
    s.drag((12.0, 10.0), (20.0, 90.0));
    assert_eq!(seen(&mut s, 200, 25), Seen::Blue);
    s.act("paint", || on.set(true));
    assert_eq!(seen(&mut s, 200, 25), Seen::Nothing, "painted");
    assert_eq!(seen(&mut s, 200, 65), Seen::Nothing, "painted, below its text");
    s.act("clear", || on.set(false));
    assert_eq!(seen(&mut s, 200, 25), Seen::Blue, "and back");
}

/// The lines whose seams are looked at.
const MANY: usize = 12;
/// A column no word of theirs reaches, inside their box.
const BESIDE: f32 = 290.0;

/// Text sizes and line heights whose lines start between pixels: code's
/// (22.75), a small paragraph's (20.8), and one (18.4) whose fourth line
/// starts, 0.3 down, on the half of a pixel: where one line's end and the
/// next one's start, each worked out by itself, differ in their last bit.
const HEIGHTS: [(f32, f32); 3] = [(14.0, 1.625), (13.0, 1.6), (16.0, 1.15)];

/// The rows of a filled column of `page` that are not in the fill's own
/// colour, from the top of the first of [`MANY`] lines to the last one's, in
/// each height, at each scale, `top` below the window's edge.
#[expect(clippy::as_conversions, reason = "rows and columns of a small window")]
fn faults(x: f32, select: bool, page: fn(f32) -> Div) -> Vec<String> {
    let mut faults = Vec::new();
    for (size, times) in HEIGHTS {
        for scale in [1.0_f32, 2.0] {
            for top in [0.0_f32, 0.3] {
                let line = size * times;
                let mut s = scaled(size, LineHeight::Relative(times), scale, move || {
                    div().padding_top(top).child(page(line)).into_element()
                });
                let last = (MANY as f32 - 1.0) * line + top;
                if select {
                    s.drag((2.0, top + 2.0), (20.0, last + line / 2.0));
                }
                s.settle().expect("settled");
                let shot = s.shot(false).expect("a shot");
                let at = |row: f32| shot.pixel((x * scale) as u32, row as u32).expect("in the window");
                let fill = at((top + line / 2.0) * scale);
                assert_ne!(fill, [255; 4], "{line} at {scale}: it is filled");
                let first = (top * scale).round();
                let rows = (last * scale).floor() - first;
                for row in (0..rows as u16).map(|n| first + f32::from(n)) {
                    let there = at(row);
                    if there != fill {
                        faults.push(format!(
                            "{line} at {scale}, {top} down: row {row} is {there:?}, not {fill:?}"
                        ));
                    }
                }
            }
        }
    }
    faults
}

/// Words so long that two go on a line and none reaches [`BESIDE`].
fn wrapping() -> String {
    ["wrappingwrapping"; MANY * 2].join(" ")
}

#[test]
fn texts_that_touch_have_no_seam_between_their_fills() {
    let faults = faults(BESIDE, true, |_| {
        let area = SelectionArea::new();
        div()
            .selection_area(&area)
            .selection_group(SelectionGroup::new(1_u64))
            .children((0..MANY).map(|_| text("let a = 1;")))
    });
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_paragraph_that_wraps_has_no_seam_between_its_lines() {
    let faults = faults(BESIDE, true, |_| {
        let area = SelectionArea::new();
        div().selection_area(&area).child(text(wrapping()))
    });
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_input_of_many_lines_has_no_seam_between_them() {
    let faults = faults(BESIDE, true, |line| {
        div().child(
            text_input(&TextField::new(wrapping()))
                .multiline()
                .width(pct(100.0))
                .height(line * 12.0),
        )
    });
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_mark_over_many_lines_has_no_seam_between_them() {
    // Of clear words, to see the fill behind them.
    let faults = faults(5.0, false, |_| {
        let words = wrapping();
        let all = TextRange::new(0..words.len());
        let mark = TextMark::new(1, all).fill(Color::hex(0x0050_a0ff).opacity(0.5));
        div()
            .text_color(Color::TRANSPARENT)
            .child(text(words).marks(vec![mark]))
    });
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
#[expect(clippy::as_conversions, reason = "rows of a small window")]
fn what_is_selected_in_one_short_line_keeps_its_height() {
    // Down to a line of one pixel, wherever between two pixels it starts.
    for line in [1.0_f32, 5.2, 22.75] {
        for scale in [1.0_f32, 2.0] {
            for top in [0.0_f32, 0.25, 0.3, 0.5, 0.75] {
                let mut s = scaled(4.0, LineHeight::Px(line), scale, move || {
                    let area = SelectionArea::new();
                    div()
                        .padding_top(top)
                        .child(div().selection_area(&area).child(text("a\nb")))
                        .into_element()
                });
                // The first line and its break: filled beside its letter.
                s.drag((0.0, top + line * 0.5), (0.0, top + line * 1.5));
                s.settle().expect("settled");
                let shot = s.shot(false).expect("a shot");
                let rows = (0..HEIGHT * scale as u32)
                    .filter(|&y| shot.pixel(200, y).expect("in the window") != [255; 4])
                    .count();
                let height = f64::from(line * scale);
                assert!(
                    (rows as f64 - height).abs() < 1.0,
                    "{line} at {scale}, {top} down: {rows} rows"
                );
            }
        }
    }
}
