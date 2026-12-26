//! Text that is no input, selected in an area (ADR-0059), driven as its user does.
//! ⌘C is not pressed here: it would write the clipboard of whoever runs this
//! (what it writes is read from `Selected::copies`).
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;

use gui::prelude::*;
use gui::{Modifiers, NamedKey, Scenario, SelectionArea, SelectionGroup, Signal, div, span, text, text_bound};

const WIDTH: f32 = 400.0;

struct Page {
    s: Scenario,
    dialog: Signal<bool>,
    area: SelectionArea,
    reply: Signal<String>,
    pressed: Rc<Cell<u32>>,
    opened: Rc<Cell<u32>>,
}

/// What the page hands out: its area, the text of its second message and whether its
/// dialog is open.
type Made = (SelectionArea, Signal<String>, Signal<bool>);

/// Two messages in an area, a button and a label in it, a text outside it.
fn page() -> Page {
    let got: Rc<Cell<Option<Made>>> = Rc::default();
    let (pressed, opened): (Rc<Cell<u32>>, Rc<Cell<u32>>) = Default::default();
    let (give, press, open) = (Rc::clone(&got), Rc::clone(&pressed), Rc::clone(&opened));
    let mut s = Scenario::measuring(
        move || {
            let (give, press, open) = (Rc::clone(&give), Rc::clone(&press), Rc::clone(&open));
            gui::component::once::component(move || {
                let area = SelectionArea::new();
                let reply = Signal::new("Second message".to_owned());
                let dialog = Signal::new(false);
                give.set(Some((area, reply, dialog)));
                let (press, open) = (Rc::clone(&press), Rc::clone(&open));
                let first = div()
                    .selection_group(SelectionGroup::new(1_u64).copies("**typed**"))
                    .child(text("One two three"))
                    .child(
                        text("")
                            .span(span("Plain "))
                            .span(span("bold").font_weight(700))
                            .span(span(" and "))
                            .span(span("link").on_click(move |_| open.set(open.get().saturating_add(1)))),
                    )
                    .child(div().selectable(false).child(text("10:45")));
                let button = div()
                    .focusable()
                    .on_click(move |_| press.set(press.get().saturating_add(1)))
                    .child(text("Button"));
                let second = div()
                    .selection_group(SelectionGroup::new(2_u64))
                    .child(text_bound(move || reply.get()));
                div()
                    .width(WIDTH)
                    .child(div().selection_area(&area).child(first).child(button).child(second))
                    .child(text("Outside"))
                    .child(gui::component::show(
                        move || dialog.get(),
                        move || {
                            gui::deferred(
                                gui::Positioning::Fill,
                                div()
                                    .child(text("Dialog"))
                                    .layer(gui::Layer::new().modal(true).on_dismiss(move |_| {
                                        dialog.set(false);
                                        gui::Dismiss::Close
                                    })),
                            )
                        },
                    ))
            })
            .into_element()
        },
        400,
        300,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.settle().expect("a first frame");
    let (area, reply, dialog) = got.get().expect("made");
    Page {
        s,
        dialog,
        area,
        reply,
        pressed,
        opened,
    }
}

impl Page {
    fn line(&self, text: &str) -> f32 {
        self.s.locate(text).expect("shown").1
    }

    fn selected(&mut self) -> Option<String> {
        self.s.settle().expect("settled");
        self.area.selected().map(|s| s.text)
    }

    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) -> Option<String> {
        self.s.drag(from, to);
        self.selected()
    }
}

fn held(set: impl Fn(&mut Modifiers)) -> Modifiers {
    let mut m = Modifiers::default();
    set(&mut m);
    m
}

fn primary() -> Modifiers {
    held(|m| {
        m.command = cfg!(target_os = "macos");
        m.control = !cfg!(target_os = "macos");
    })
}

#[test]
fn a_drag_selects_across_paragraphs_and_groups_either_way() {
    let mut p = page();
    let (top, bottom) = (p.line("One two three"), p.line("Second message"));
    let all = "One two three\n\nPlain bold and link\n\nSecond message";
    assert_eq!(p.drag((0.0, top), (WIDTH - 1.0, bottom)).as_deref(), Some(all));
    let selected = p.area.selected().expect("selected");
    assert_eq!(selected.groups, [1, 2]);
    assert!(selected.settled, "the press has ended");
    assert_eq!(p.drag((WIDTH - 1.0, bottom), (0.0, top)).as_deref(), Some(all));
    // The label and the button between them are in neither.
    p.s.click(WIDTH - 1.0, p.line("Outside"));
    assert_eq!(p.selected(), None, "a press outside clears it");
}

#[test]
fn clicks_take_a_word_then_the_line_and_shift_extends() {
    let mut p = page();
    let (x, y) = (10.0, p.line("One two three"));
    p.s.click(x, y);
    assert_eq!(p.selected(), None);
    p.s.click(x, y);
    assert_eq!(p.selected().as_deref(), Some("One"));
    p.s.click(x, y);
    assert_eq!(p.selected().as_deref(), Some("One two three"));
    p.s.click(0.0, p.line("Second message"));
    p.s.click_with(WIDTH - 1.0, p.line("Second message"), held(|m| m.shift = true));
    assert_eq!(p.selected().as_deref(), Some("Second message"));
}

#[test]
fn select_all_takes_the_message_pressed_and_escape_clears() {
    let mut p = page();
    p.s.click(10.0, p.line("One two three"));
    p.s.shortcut('a', primary());
    assert_eq!(p.selected().as_deref(), Some("One two three\n\nPlain bold and link"));
    p.s.press(NamedKey::Escape, Modifiers::default());
    assert_eq!(p.selected(), None);
}

#[test]
fn a_control_keeps_its_press_and_a_link_opens_unless_dragged() {
    let mut p = page();
    let top = p.line("One two three");
    p.drag((0.0, top), (WIDTH - 1.0, top));
    p.s.click_text("Button").expect("pressed");
    assert_eq!(p.pressed.get(), 1);
    assert_eq!(
        p.selected().as_deref(),
        Some("One two three"),
        "still there for the button to use"
    );
    p.s.click_text("link").expect("opened");
    assert_eq!(p.opened.get(), 1);
    let (x, y) = p.s.locate("link").expect("shown");
    assert_eq!(
        p.drag((x, y), (0.0, y)).map(|t| t.starts_with("Plain bold and ")),
        Some(true)
    );
    assert_eq!(p.opened.get(), 1, "a drag opens nothing");
}

#[test]
fn a_reply_that_grows_keeps_what_is_selected_and_one_that_changes_does_not() {
    let mut p = page();
    let y = p.line("Second message");
    p.drag((0.0, y), (WIDTH - 1.0, y));
    let reply = p.reply;
    p.s.act("more of the reply", || reply.set("Second message goes on".to_owned()));
    assert_eq!(p.selected().as_deref(), Some("Second message"));
    p.s.hover(5.0, 290.0);
    assert_eq!(p.selected().as_deref(), Some("Second message"));
    p.s.act("another reply", || reply.set("Other words entirely".to_owned()));
    p.s.settle().expect("settled");
    p.s.hover(6.0, 290.0);
    assert_eq!(p.selected(), None);
}

#[test]
fn what_is_selected_is_painted() {
    let mut p = page();
    let y = p.line("One two three");
    let before = p.s.shot(false).expect("a picture");
    p.drag((0.0, y), (WIDTH - 1.0, y));
    p.s.hover(5.0, 290.0);
    p.s.settle().expect("settled");
    let after = p.s.shot(false).expect("a picture");
    if let Some(dir) = std::env::var_os("SELECTION_SHOTS") {
        let dir = std::path::PathBuf::from(dir);
        after.save_png(dir.join("selected.png")).expect("saved");
    }
    assert!(before != after, "a highlight shows");
}

#[test]
fn copy_writes_a_message_as_typed_only_when_all_of_it_is_selected() {
    let mut p = page();
    let top = p.line("One two three");
    p.drag((0.0, top), (WIDTH - 1.0, top));
    let copies = |p: &Page| p.area.selected().map(|s| s.copies);
    assert_eq!(copies(&p).as_deref(), Some("One two three"), "one paragraph of two");
    p.s.shortcut('a', primary());
    p.s.settle().expect("settled");
    assert_eq!(copies(&p).as_deref(), Some("**typed**"));
}

#[test]
fn a_dialog_over_the_area_takes_the_keys() {
    let mut p = page();
    let top = p.line("One two three");
    p.drag((0.0, top), (WIDTH - 1.0, top));
    let dialog = p.dialog;
    p.s.act("open the dialog", || dialog.set(true));
    p.s.settle().expect("settled");
    p.s.shortcut('a', primary());
    assert_eq!(
        p.selected().as_deref(),
        Some("One two three"),
        "⌘A is not for what is behind"
    );
    p.s.press(NamedKey::Escape, Modifiers::default());
    p.s.settle().expect("settled");
    assert!(!p.dialog.get_untracked(), "Escape closes the dialog");
    assert_eq!(p.selected().as_deref(), Some("One two three"));
}

#[test]
fn code_that_scrolls_is_selected_a_line_apart_without_its_numbers() {
    let got: Rc<Cell<Option<SelectionArea>>> = Rc::default();
    let give = Rc::clone(&got);
    let mut s = Scenario::measuring(
        move || {
            let give = Rc::clone(&give);
            gui::component::once::component(move || {
                let area = SelectionArea::new();
                give.set(Some(area));
                let line = |number: &'static str, code: &'static str| {
                    div()
                        .display(Display::Flex)
                        .child(div().selectable(false).child(text(number)))
                        .child(text(code))
                };
                div()
                    .width(WIDTH)
                    .selection_area(&area)
                    .child(text("Before"))
                    .child(
                        div().focusable().overflow(Overflow::Scroll).child(
                            div()
                                .selection_lines()
                                .child(line("1", "let a = 1;"))
                                .child(line("2", "let b = 2;")),
                        ),
                    )
                    .child(text("After"))
            })
            .into_element()
        },
        400,
        300,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("settled");
    let area = got.take().expect("built");
    let (top, bottom) = (
        s.locate("Before").expect("shown").1,
        s.locate("After").expect("shown").1,
    );
    s.drag((0.0, top), (WIDTH - 1.0, bottom));
    let selected = area.selected().expect("selected").text;
    assert_eq!(selected, "Before\n\nlet a = 1;\nlet b = 2;\n\nAfter");
    // A press on the code itself selects there too.
    s.click(WIDTH - 1.0, bottom);
    let code = s.locate("let a = 1;").expect("shown");
    s.click(code.0, code.1);
    s.click(code.0, code.1);
    s.click(code.0, code.1);
    assert_eq!(area.selected().expect("selected").text, "let a = 1;");
}

/// The width of a column of [`table`].
const COLUMN: f32 = 90.0;

fn row(cells: Vec<gui::Div>) -> gui::Div {
    div()
        .display(Display::Flex)
        .selection_cells()
        .children(cells.into_iter().map(|cell| cell.width(COLUMN).flex_shrink(0.0)))
}

fn cell(content: &'static str) -> gui::Div {
    div().child(text(content))
}

/// A table with a paragraph before and after it, its rows in groups: cells
/// that are empty, hold two paragraphs, a line break, a table or no text to
/// select, and one of two columns.
fn table() -> (Scenario, SelectionArea) {
    let got: Rc<Cell<Option<SelectionArea>>> = Rc::default();
    let give = Rc::clone(&got);
    let mut s = Scenario::measuring(
        move || {
            let give = Rc::clone(&give);
            gui::component::once::component(move || {
                let area = SelectionArea::new();
                give.set(Some(area));
                let inner = div()
                    .selection_lines()
                    .child(
                        div()
                            .selection_cells()
                            .child(div().child(text("i1")))
                            .child(div().child(text("i2"))),
                    )
                    .child(div().selection_cells().child(div().child(text("i3"))));
                // As an app builds rows from its data.
                let listed = gui::component::each(
                    || vec!["Rust", "Go"],
                    |name: &&'static str| (*name).to_owned(),
                    |item| {
                        let name = item.item();
                        row(vec![cell(name), cell(""), cell("one\ntwo"), cell("")])
                    },
                );
                let body = div()
                    .child(listed)
                    .child(row(vec![cell(""), cell(""), cell(""), cell("")]))
                    .child(row(vec![
                        div().child(text("p1")).child(text("p2")),
                        div().child(inner),
                        div().selectable(false).child(text("skipped")),
                        cell("last"),
                    ]));
                let foot = div().child(
                    div()
                        .display(Display::Flex)
                        .selection_cells()
                        .child(cell("Total").width(COLUMN * 3.0).grid_column_span(3))
                        .child(cell("42").width(COLUMN)),
                );
                div()
                    .width(WIDTH)
                    .selection_area(&area)
                    .child(text("Before"))
                    .child(
                        div()
                            .selection_lines()
                            .child(div().child(row(vec![cell(""), cell("Head"), cell("Use"), cell("End")])))
                            .child(body)
                            .child(foot)
                            .child(text("Caption")),
                    )
                    .child(text("After"))
            })
            .into_element()
        },
        400,
        400,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.settle().expect("settled");
    (s, got.take().expect("built"))
}

/// What a drag from the start of column `from.0` on the line of `from.1` to
/// the end of column `to.0` on that of `to.1` selects.
fn dragged(s: &mut Scenario, area: SelectionArea, from: (f32, &str), to: (f32, &str)) -> String {
    let y = |s: &Scenario, text: &str| s.locate(text).expect("shown").1;
    let (top, bottom) = (y(s, from.1), y(s, to.1));
    s.drag((from.0 * COLUMN + 1.0, top), ((to.0 + 1.0) * COLUMN - 1.0, bottom));
    s.settle().expect("settled");
    area.selected().expect("selected").copies
}

#[test]
fn a_table_is_copied_as_rows_of_cells_that_keep_their_columns() {
    let (mut s, area) = table();
    let rows = "\tHead\tUse\tEnd\nRust\t\tone two\t\nGo\t\tone two\t\np1 p2\ti1 i2 i3\t\tlast\nTotal\t\t\t42";
    assert_eq!(
        dragged(&mut s, area, (0.0, "Before"), (3.0, "After")),
        format!("Before\n\n{rows}\n\nCaption\n\nAfter")
    );
    // The first cell is empty: its column is there all the same.
    assert_eq!(dragged(&mut s, area, (1.0, "Head"), (3.0, "Total")), rows);
}

#[test]
fn a_cell_that_spans_more_columns_moves_what_is_selected_after_it() {
    type Made = (SelectionArea, Signal<u16>);
    let got: Rc<Cell<Option<Made>>> = Rc::default();
    let give = Rc::clone(&got);
    let mut s = Scenario::measuring(
        move || {
            let give = Rc::clone(&give);
            gui::component::once::component(move || {
                let (area, span) = (SelectionArea::new(), Signal::new(1_u16));
                give.set(Some((area, span)));
                div().width(WIDTH).selection_area(&area).child(row(vec![
                    cell("Total").grid_column_span(move || span.get()),
                    cell("42"),
                ]))
            })
            .into_element()
        },
        400,
        100,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("settled");
    let (area, span) = got.take().expect("built");
    assert_eq!(dragged(&mut s, area, (0.0, "Total"), (1.0, "42")), "Total\t42");
    s.act("another span", || span.set(2));
    s.settle().expect("settled");
    assert_eq!(area.selected().expect("selected").copies, "Total\t\t42");
}

#[test]
fn a_selection_within_a_row_or_a_cell_has_nothing_around_it() {
    let (mut s, area) = table();
    assert_eq!(dragged(&mut s, area, (1.0, "Head"), (2.0, "Head")), "Head\tUse");
    assert_eq!(
        dragged(&mut s, area, (2.0, "Head"), (0.0, "Rust")),
        "\t\tUse\tEnd\nRust"
    );
    // One cell is text as any other: its paragraphs, its line break.
    assert_eq!(dragged(&mut s, area, (0.0, "p1"), (0.0, "p2")), "p1\n\np2");
    // A table in a cell, selected alone, is a table.
    assert_eq!(dragged(&mut s, area, (1.0, "i1"), (1.0, "i3")), "i1\ti2\ni3");
}
