//! A selection is made by character, word or paragraph and goes on by that
//! unit, in an input and in an area alike (ADR-0059). What each gesture gives
//! is what `NSTextView` gave for the same text and gesture
//! (`docs/research-2026-12-24-text-selection-ux.md`).
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]
#![expect(clippy::arithmetic_side_effects, reason = "places on a small page")]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::prelude::*;
use gui::style::Cursor;
use gui::window::Input;
use gui::{Modifiers, NamedKey, Scenario, SelectionArea, TextField, TextRange, TextRef, div, text, text_input};

const ONE: &str = "alpha beta-gamma delta, epsilon";
const TWO: &str = "second paragraph here now";
const THREE: &str = "third line";
const FIELD_TOP: f32 = 200.0;

#[derive(Clone, Copy)]
struct Made {
    area: SelectionArea,
    field: TextField,
    texts: [TextRef; 3],
    value: TextRef,
}

/// Where a page's text is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum In {
    Area,
    Field,
}

struct Page {
    s: Scenario,
    made: Made,
    within: In,
}

/// The same three paragraphs in an area, and as the value of an input.
fn page(within: In) -> Page {
    let got: Rc<Cell<Option<Made>>> = Rc::default();
    let give = Rc::clone(&got);
    let mut s = Scenario::measuring(
        move || {
            let give = Rc::clone(&give);
            gui::component::once::component(move || {
                let made = Made {
                    area: SelectionArea::new(),
                    field: TextField::new(format!("{ONE}\n{TWO}\n{THREE}")),
                    texts: [TextRef::new(), TextRef::new(), TextRef::new()],
                    value: TextRef::new(),
                };
                give.set(Some(made));
                let [one, two, three] = &made.texts;
                div()
                    .width(400.0)
                    .child(
                        div()
                            .height(FIELD_TOP)
                            .selection_area(&made.area)
                            .child(text(ONE).text_ref(one))
                            .child(text(TWO).text_ref(two))
                            .child(text(THREE).text_ref(three)),
                    )
                    .child(
                        text_input(&made.field)
                            .multiline()
                            .width(400.0)
                            .height(90.0)
                            .text_ref(&made.value),
                    )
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
    let made = got.take().expect("made");
    Page { s, made, within }
}

impl Page {
    /// The middle of `word` on screen.
    fn at(&mut self, word: &str) -> (f32, f32) {
        let all = format!("{ONE}\n{TWO}\n{THREE}");
        let from = all.find(word).expect("a word of the text");
        self.place(from, from + word.len())
    }

    /// The middle of bytes `from..to` of the whole text on screen.
    fn place(&mut self, from: usize, to: usize) -> (f32, f32) {
        self.s.settle().expect("settled");
        let (within, made) = (self.within, self.made);
        let [one, two, three] = made.texts;
        let (paragraph, start, own) = match from {
            n if n <= ONE.len() => (ONE, 0, one),
            n if n <= ONE.len() + 1 + TWO.len() => (TWO, ONE.len() + 1, two),
            _ => (THREE, ONE.len() + TWO.len() + 2, three),
        };
        let rects = self.s.read(|| match within {
            In::Area => own.rects(TextRange::new(from - start..to - start)),
            In::Field => made.value.rects(TextRange::new(from..to)),
        });
        let b = rects.first().expect("laid out").bounds;
        let y = match within {
            In::Area => self.s.locate(paragraph).expect("shown").1,
            In::Field => FIELD_TOP + b.y + b.height / 2.0,
        };
        (b.x + b.width / 2.0, y)
    }

    fn clicks(&mut self, n: usize, at: (f32, f32)) {
        for _ in 0..n {
            self.s.click(at.0, at.1);
        }
    }

    /// Press `n` times at `from`, the last held and moved to `to`.
    fn drag(&mut self, n: usize, from: (f32, f32), to: (f32, f32)) {
        self.clicks(n - 1, from);
        self.s.drag(from, to);
    }

    fn selected(&mut self) -> String {
        self.s.settle().expect("settled");
        let (within, made) = (self.within, self.made);
        self.s.read(|| match within {
            In::Area => made.area.selected().map(|s| s.text).unwrap_or_default(),
            In::Field => made.field.edit.with(|e| e.selected_text().to_owned()),
        })
    }
}

fn held(set: impl Fn(&mut Modifiers)) -> Modifiers {
    let mut m = Modifiers::default();
    set(&mut m);
    m
}

fn shift() -> Modifiers {
    held(|m| m.shift = true)
}

/// What a gesture selects, in an area and in an input.
#[track_caller]
fn both(does: impl Fn(&mut Page), selects: &str) {
    for within in [In::Area, In::Field] {
        let mut p = page(within);
        does(&mut p);
        assert_eq!(p.selected(), selects, "{within:?}");
    }
}

#[test]
fn two_clicks_select_a_word_or_what_is_between_words() {
    both(
        |p| {
            let at = p.at("beta");
            p.clicks(2, at);
        },
        "beta",
    );
    both(
        |p| {
            let at = p.at("-");
            p.clicks(2, at);
        },
        "-",
    );
    // The last letter's far half is that word too.
    both(
        |p| {
            let from = ONE.find("beta").expect("there") + 3;
            let (x, y) = p.place(from, from + 1);
            p.clicks(2, (x + 2.0, y));
        },
        "beta",
    );
}

#[test]
fn a_press_after_two_clicks_goes_on_by_the_word_either_way() {
    both(
        |p| {
            let (from, to) = (p.at("beta"), p.at("delta"));
            p.drag(2, from, to);
        },
        "beta-gamma delta",
    );
    both(
        |p| {
            let (from, to) = (p.at("delta"), p.at("alpha"));
            p.drag(2, from, to);
        },
        "alpha beta-gamma delta",
    );
    // Back over the word pressed, it is whole still.
    both(
        |p| {
            let (from, to) = (p.at("gamma"), p.at("alpha"));
            p.clicks(1, from);
            p.s.send(Input::MouseDown { x: from.0, y: from.1 });
            for (x, y) in [to, from] {
                p.s.send(Input::PointerMoved { x, y });
            }
            p.s.send(Input::MouseUp { x: from.0, y: from.1 });
        },
        "gamma",
    );
}

#[test]
fn shift_click_goes_on_by_the_unit_from_the_far_end() {
    both(
        |p| {
            let (from, to) = (p.at("beta"), p.at("epsilon"));
            p.clicks(2, from);
            p.s.click_with(to.0, to.1, shift());
        },
        "beta-gamma delta, epsilon",
    );
    // Before what a drag selected, it goes on from the end of it.
    if cfg!(target_os = "macos") {
        both(
            |p| {
                let (from, to) = (p.place(6, 7), p.place(24, 25));
                p.drag(1, (from.0 - 4.0, from.1), (to.0 + 4.0, to.1));
                let (x, y) = p.place(1, 2);
                p.s.click_with(x - 3.0, y, shift());
            },
            "lpha beta-gamma delta, e",
        );
    }
}

#[test]
fn three_clicks_select_a_paragraph_and_go_on_by_it() {
    let clicks = |p: &mut Page| {
        let at = p.at("beta");
        p.clicks(3, at);
    };
    let drags = |p: &mut Page| {
        let (from, to) = (p.at("beta"), p.at("here"));
        p.drag(3, from, to);
    };
    // The line break is the input's own text; between an area's texts there
    // is none to select.
    let mut p = page(In::Field);
    clicks(&mut p);
    assert_eq!(p.selected(), format!("{ONE}\n"));
    let mut p = page(In::Field);
    drags(&mut p);
    assert_eq!(p.selected(), format!("{ONE}\n{TWO}\n"));
    let mut p = page(In::Area);
    clicks(&mut p);
    assert_eq!(p.selected(), ONE);
    let mut p = page(In::Area);
    drags(&mut p);
    assert_eq!(p.selected(), format!("{ONE}\n\n{TWO}"));
}

#[test]
fn a_click_in_a_selection_ends_it() {
    both(
        |p| {
            let at = p.at("beta");
            p.clicks(2, at);
            p.s.wait(Duration::from_secs(3));
            p.clicks(1, at);
        },
        "",
    );
}

#[test]
fn shift_and_the_arrows_extend() {
    let after = |keys: &'static [(NamedKey, bool, bool)]| {
        move |p: &mut Page| {
            let at = p.at("beta");
            p.clicks(2, at);
            for &(key, word, line) in keys {
                let m = held(|m| {
                    m.shift = true;
                    m.alt = word && cfg!(target_os = "macos");
                    m.control = word && !cfg!(target_os = "macos");
                    m.command = line;
                });
                p.s.press(key, m);
            }
        }
    };
    both(after(&[(NamedKey::ArrowRight, false, false)]), "beta-");
    both(after(&[(NamedKey::ArrowRight, true, false)]), "beta-gamma");
    if cfg!(target_os = "macos") {
        both(
            after(&[(NamedKey::ArrowRight, false, true)]),
            "beta-gamma delta, epsilon",
        );
        // A word just selected has no direction: it grows the way of the key.
        both(after(&[(NamedKey::ArrowLeft, false, false)]), " beta");
    }
    // Once it has one, the key back takes back.
    both(
        after(&[
            (NamedKey::ArrowRight, false, false),
            (NamedKey::ArrowRight, false, false),
            (NamedKey::ArrowLeft, false, false),
        ]),
        "beta-",
    );
}

#[test]
fn shift_and_the_arrows_cross_an_areas_texts() {
    let mut p = page(In::Area);
    let at = p.at("epsilon");
    p.clicks(2, at);
    p.s.press(NamedKey::ArrowRight, shift());
    assert_eq!(p.selected(), "epsilon", "nothing of the next text yet");
    p.s.press(NamedKey::ArrowRight, shift());
    assert_eq!(p.selected(), "epsilon\n\ns");
    p.s.press(NamedKey::ArrowDown, shift());
    assert!(
        p.selected().starts_with(&format!("epsilon\n\n{TWO}\n\nt")),
        "{}",
        p.selected()
    );
    p.s.press(NamedKey::ArrowUp, shift());
    p.s.press(NamedKey::ArrowUp, shift());
    assert!(!p.selected().contains("second"), "{}", p.selected());
    // Down past the last line, to the end of the text.
    for _ in 0..4 {
        p.s.press(NamedKey::ArrowDown, shift());
    }
    assert!(p.selected().ends_with(THREE), "{}", p.selected());
}

#[test]
fn the_pointer_is_an_i_beam_over_text_that_can_be_selected() {
    let mut p = page(In::Area);
    let (x, y) = p.at("beta");
    p.s.hover(x, y);
    assert_eq!(p.s.cursor(), Cursor::Text);
    p.s.hover(x, 150.0);
    assert_eq!(p.s.cursor(), Cursor::Default, "below the text");
    // While it selects it stays one, wherever it goes.
    p.s.send(Input::PointerMoved { x, y });
    p.s.send(Input::MouseDown { x, y });
    p.s.send(Input::PointerMoved { x, y: 150.0 });
    assert_eq!(p.s.cursor(), Cursor::Text);
    p.s.send(Input::MouseUp { x, y: 150.0 });
}

#[test]
fn how_soon_a_click_follows_is_the_systems() {
    let mut p = page(In::Area);
    let (x, y) = p.at("beta");
    p.s.click(x, y);
    p.s.wait(Duration::from_millis(700));
    p.s.click(x, y);
    assert_eq!(
        p.selected(),
        "",
        "two clicks 700 ms apart are not one double click by default"
    );
    p.s.wait(Duration::from_secs(3));
    p.s.set_double_click_time(Duration::from_secs(2));
    p.s.click(x, y);
    p.s.wait(Duration::from_millis(700));
    p.s.click(x, y);
    assert_eq!(p.selected(), "beta");
}
