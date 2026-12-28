//! A panel's footer stays in view while its header and body scroll above it,
//! on a phone whose keyboard leaves less room than the panel is tall (D567).

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;

use gui::app::Scenario;
use gui::environment::set_touch_primary;
use gui::geometry::NodeId;
use gui::prelude::*;
use gui::window::Input;
use gui::{Bounds, Edges, Element, PointerKind, Signal, TextField, TouchEvent, TouchPhase, component::once, div};
use shadcn::design::{Design, LUMA, LYRA, MAIA, MIRA, NOVA, RHEA, SERA, VEGA};
use shadcn::{
    ButtonSize, ButtonVariant, DrawerDirection, SheetSide, alert_dialog, button, dialog, drawer, input, sheet,
};

/// The fields of a form taller than what a keyboard leaves, the last one first.
const FIELDS: [&str; 7] = ["last", "f5", "f4", "f3", "f2", "f1", "f0"];

type Panel = fn(Signal<bool>, TextField) -> Element;

fn form(last: TextField) -> gui::Div {
    div()
        .display(Display::Grid)
        .gap(16.0)
        .padding_x(8.0)
        .children(FIELDS.into_iter().rev().map(move |name| {
            let field = if name == "last" { last } else { TextField::new("") };
            input().field(field).named(name).into_element()
        }))
}

fn save() -> impl IntoElement {
    button(ButtonVariant::Default, ButtonSize::Default)
        .named("save")
        .child("Save")
}

fn a_dialog(open: Signal<bool>, last: TextField) -> Element {
    dialog("Token", move |p| p.child(form(last)).footer(|f| f.child(save())))
        .open(open)
        .into_element()
}
fn an_alert(open: Signal<bool>, last: TextField) -> Element {
    alert_dialog("Token", move |p| p.child(form(last)).footer(|f| f.child(save())))
        .open(open)
        .into_element()
}
fn a_bottom_sheet(open: Signal<bool>, last: TextField) -> Element {
    sheet(SheetSide::Bottom, "Token", move |p| {
        p.child(form(last)).footer(|f| f.child(save()))
    })
    .open(open)
    .into_element()
}
fn a_top_sheet(open: Signal<bool>, last: TextField) -> Element {
    sheet(SheetSide::Top, "Token", move |p| {
        p.child(form(last)).footer(|f| f.child(save()))
    })
    .open(open)
    .into_element()
}
fn a_side_sheet(open: Signal<bool>, last: TextField) -> Element {
    sheet(SheetSide::Right, "Token", move |p| {
        p.child(form(last)).footer(|f| f.child(save()))
    })
    .open(open)
    .into_element()
}
fn a_drawer(open: Signal<bool>, last: TextField) -> Element {
    drawer(DrawerDirection::Down, "Token", move |p| {
        p.child(form(last)).footer(|f| f.child(save()))
    })
    .open(open)
    .into_element()
}

const PANELS: [(&str, Panel); 6] = [
    ("dialog", a_dialog),
    ("alert dialog", an_alert),
    ("bottom sheet", a_bottom_sheet),
    ("top sheet", a_top_sheet),
    ("side sheet", a_side_sheet),
    ("drawer", a_drawer),
];

struct Phone {
    s: Scenario,
    open: Signal<bool>,
    last: TextField,
}

impl Phone {
    /// `panel` open on a phone `width` by `height` with no keyboard up.
    fn new(panel: Panel, width: u32, height: u32) -> Self {
        let open = Signal::new(true);
        let got: Rc<Cell<Option<TextField>>> = Rc::default();
        let give = Rc::clone(&got);
        let mut s = Scenario::measuring(
            move || {
                let give = Rc::clone(&give);
                once::component(move || {
                    let last = TextField::new("");
                    give.set(Some(last));
                    panel(open, last)
                })
                .into_element()
            },
            width,
            height,
            1.0,
        )
        .expect("a scenario");
        s.act("a phone", || set_touch_primary(true));
        s.settle().expect("open");
        let last = got.get().expect("the field is made");
        Self { s, open, last }
    }

    /// The keyboard comes up over the window's lowest `keyboard` points.
    fn keyboard(&mut self, (width, height): (u32, u32), keyboard: u16) {
        self.s
            .resize(width, height.saturating_sub(u32::from(keyboard)))
            .expect("resized");
        self.s.insets(Some(Edges::default()), f32::from(keyboard));
        self.s.settle().expect("the keyboard is up");
    }

    fn node(&self, name: &str) -> (NodeId, Bounds) {
        let frame = self.s.last();
        let node = frame.walk().find(|n| n.name == Some(name)).expect("a named node");
        (node.id, gui::testing::window_bounds(frame, node))
    }

    fn finger(&mut self, phase: TouchPhase, y: f32) {
        let touch = TouchEvent::for_test(1, PointerKind::Touch, phase, 195.0, y);
        self.s.send(Input::Touch(touch));
        self.s.settle().expect("settled");
    }

    /// A finger dragged from `from` to `to`, and lifted once it rests.
    fn drag(&mut self, from: f32, to: f32) {
        self.finger(TouchPhase::Started, from);
        for k in 1..=10_u8 {
            self.finger(TouchPhase::Moved, from + (to - from) * f32::from(k) / 10.0);
            self.s.wait(std::time::Duration::from_millis(16));
        }
        self.s.wait(std::time::Duration::from_millis(300));
        self.finger(TouchPhase::Ended, to);
    }
}

#[test]
fn the_footer_and_the_focused_field_stay_above_a_keyboard() {
    for (name, panel) in PANELS {
        let mut p = Phone::new(panel, 390, 844);
        let last = p.last;
        p.s.act("a tap on the last field", || last.focus.focus());
        p.keyboard((390, 844), 458);
        let (field, save) = (p.node("last").1, p.node("save").1);
        assert!(
            save.y > 0.0 && save.bottom() <= 386.0,
            "{name}: the button is in the window: {save:?}"
        );
        assert!(
            field.y > 0.0 && field.bottom() < save.y,
            "{name}: the field is above the button: {field:?} {save:?}"
        );
        assert!(p.node("f0").1.y < 0.0, "{name}: the body scrolled to show it");
    }
}

fn presets() -> [Design; 8] {
    [VEGA, NOVA, MAIA, LYRA, MIRA, LUMA, RHEA, SERA]
}

/// The panels with an X in their corner.
const WITH_AN_X: [(&str, Panel); 4] = [
    ("dialog", a_dialog),
    ("bottom sheet", a_bottom_sheet),
    ("top sheet", a_top_sheet),
    ("side sheet", a_side_sheet),
];

/// What scrolls above a footer is cut below the corner X in every preset, at
/// any offset, and the X closes the panel from there.
#[test]
fn nothing_scrolls_under_the_corner_x() {
    for (name, panel) in WITH_AN_X {
        for preset in presets() {
            let mut p = Phone::new(panel, 390, 844);
            p.s.act(preset.name, || shadcn::use_design().set(preset.clone()));
            p.keyboard((390, 844), 458);
            let start = p.node("f0").1.y;
            let x = p.node("dialog-close").1;
            for _ in 0..8 {
                let port = p.node("dialog-body").1;
                assert!(port.y >= x.bottom(), "{name} {}: {port:?} {x:?}", preset.name);
                p.s.hover(195.0, 150.0);
                p.s.wheel(15.0);
                p.s.settle().expect("scrolled");
            }
            assert!(p.node("f0").1.y < start - 50.0, "{name} {}: it scrolled", preset.name);
            assert_eq!(p.node("dialog-close").1, x, "{name} {}: the X stays put", preset.name);
            p.s.click(x.x + x.width / 2.0, x.y + x.height / 2.0);
            p.s.settle().expect("closed");
            let open = p.open;
            assert!(!p.s.read(|| open.get()), "{name} {}: the X closes it", preset.name);
        }
    }
}

/// Room is kept beside the X only where the panel is too tall: one that fits,
/// to the last point, has the boxes it has in a tall window.
#[test]
fn a_panel_that_fits_keeps_its_boxes_beside_the_x() {
    let bare: Panel = |open, last| {
        dialog("Token", move |p| {
            p.padding(0.0).child(form(last)).footer(|f| f.child(save()))
        })
        .open(open)
        .into_element()
    };
    let panels: [(&str, Panel, u32); 3] = [
        ("dialog", a_dialog, 32),
        ("bottom sheet", a_bottom_sheet, 0),
        ("bare", bare, 32),
    ];
    for (name, panel, margins) in panels {
        let surface = if name == "bottom sheet" {
            "sheet-content"
        } else {
            "dialog-content"
        };
        let mut p = Phone::new(panel, 390, 844);
        let boxes = |p: &Phone| {
            let top = p.node(surface).1.y;
            ["dialog-body", "f0", "last", "save"].map(|n| {
                let b = p.node(n).1;
                (b.x, b.y - top, b.width, b.height)
            })
        };
        let whole = boxes(&p);
        let tall = p.node(surface).1.height;
        let points = (0..844_u16).find(|h| f32::from(*h) >= tall).expect("it fits a phone");
        let needs = u32::from(points) + margins;
        // Down past where it stops fitting by more than the X's room, and back up.
        for height in (needs - 45..=needs + 3).rev().chain(needs - 45..=needs + 3) {
            p.s.resize(390, height).expect("resized");
            p.s.settle().expect("settled");
            if height >= needs {
                assert_eq!(boxes(&p), whole, "{name} at {height}, needs {needs}");
            } else {
                let (port, x) = (p.node("dialog-body").1, p.node("dialog-close").1);
                assert!(
                    port.y >= x.bottom(),
                    "{name} at {height}, needs {needs}: {port:?} {x:?}"
                );
            }
        }
    }
}

/// Content a quarter of a point too tall starts below the X, and content that
/// just fits does not, whichever way it came there and at any scale.
#[test]
fn room_is_kept_from_the_first_fraction_that_scrolls() {
    for scale in [1.0, 1.5, 2.0] {
        // A panel of 300 in a window that leaves it 300: its border, its padding, its text and its gaps take the rest.
        let height = Signal::new(100.0_f32);
        let mut s = Scenario::measuring(
            move || {
                dialog("Token", |p| {
                    p.child(div().named("content").height(move || height.get()))
                        .footer(|f| f.child(save()))
                })
                .default_open(true)
                .into_element()
            },
            390,
            332,
            scale,
        )
        .expect("a scenario");
        s.settle().expect("open");
        let bounds = |s: &Scenario, name: &str| {
            let frame = s.last();
            let node = frame.walk().find(|n| n.name == Some(name)).expect("a named node");
            gui::testing::window_bounds(frame, node)
        };
        let fits = 100.0 + 300.0 - bounds(&s, "dialog-content").height;
        let quarters = [-0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0, 11.75, 12.0, 12.25];
        for over in quarters.into_iter().chain(quarters.into_iter().rev()) {
            s.act("content", || height.set(fits + over));
            s.settle().expect("settled");
            let (port, x) = (bounds(&s, "dialog-body"), bounds(&s, "dialog-close"));
            assert_eq!(
                port.y >= x.bottom(),
                over > 0.0,
                "{over} over at {scale}: {port:?} {x:?}"
            );
        }
    }
}

/// At the least height a footer stays at, a field under its label still has
/// room between the X and the footer.
#[test]
fn a_field_has_room_below_the_x_where_the_footer_just_stays() {
    for (name, panel) in WITH_AN_X {
        for preset in presets() {
            let mut p = Phone::new(panel, 390, 844);
            p.s.act(preset.name, || shadcn::use_design().set(preset.clone()));
            p.keyboard((390, 844), 844 - 217);
            let (port, save) = (p.node("dialog-body").1, p.node("save").1);
            assert!(save.bottom() <= 217.0, "{name} {}: {save:?}", preset.name);
            assert!(port.height >= 58.0, "{name} {}: {port:?}", preset.name);
        }
    }
}

/// On its side with the keyboard up, a phone leaves less than a field above
/// a footer that stays, so the panel scrolls whole, and nothing is made again.
#[test]
fn in_very_little_room_the_footer_scrolls_with_the_body() {
    for (name, panel) in PANELS {
        let mut p = Phone::new(panel, 844, 390);
        let (last, body) = (p.last, p.node("dialog-body").0);
        p.s.act("typed", || last.set_text("kept"));
        p.keyboard((844, 390), 210);
        let save = p.node("save").1;
        assert!(save.y > 180.0, "{name}: the footer is below the window: {save:?}");
        p.s.hover(600.0, 100.0);
        p.s.wheel(2000.0);
        p.s.settle().expect("scrolled");
        let save = p.node("save").1;
        assert!(save.y > 0.0 && save.bottom() <= 180.0, "{name}: scrolled to: {save:?}");
        p.s.hover(600.0, 100.0);
        p.s.wheel(-2000.0);
        p.s.settle().expect("scrolled back");
        let first = p.node("f0").1;
        assert!(first.y > 0.0, "{name}: its start is reached: {first:?}");
        p.keyboard((844, 390), 0);
        assert_eq!(p.node("dialog-body").0, body, "{name}: the same node");
        assert_eq!(p.s.read(|| last.text()), "kept", "{name}");
    }
}

/// Without a footer a panel is laid out as it always was, and what the app
/// chose for a panel with one stays.
#[test]
fn a_panel_without_a_footer_and_the_apps_own_style_are_left_alone() {
    let tall: Panel = |open, _| {
        sheet(SheetSide::Bottom, "Token", |p| {
            p.child(div().height(600.0).flex_shrink(0.0))
        })
        .open(open)
        .into_element()
    };
    let mut p = Phone::new(tall, 390, 844);
    let before = p.node("sheet-content").1.height;
    p.keyboard((390, 844), 458);
    assert_eq!(p.node("sheet-content").1.height, before, "no limit of its own");

    let limited: Panel = |open, last| {
        sheet(SheetSide::Bottom, "Token", move |p| {
            p.max_height(300.0).child(form(last)).footer(|f| f.child(save()))
        })
        .open(open)
        .into_element()
    };
    let p = Phone::new(limited, 390, 844);
    assert_eq!(p.node("sheet-content").1.height, 300.0, "the app's limit");
    let hidden: Panel = |open, _| {
        dialog("Token", |p| p.display(Display::None).footer(|f| f.child(save())))
            .open(open)
            .into_element()
    };
    let p = Phone::new(hidden, 390, 844);
    let shown = p.s.last().walk().any(|n| n.name == Some("save"));
    assert!(!shown, "a panel the app hides stays hidden");
}

/// A finger dragged over a drawer's body scrolls it, and at its start, going
/// on toward the drawer's edge, closes the drawer.
#[test]
fn a_drawer_still_swipes_closed_from_its_scrolling_body() {
    let mut p = Phone::new(a_drawer, 390, 844);
    p.keyboard((390, 844), 458);
    let start = p.node("f0").1.y;
    p.drag(230.0, 130.0);
    assert!(p.node("f0").1.y < start - 50.0, "the body scrolled");
    let open = p.open;
    assert!(p.s.read(|| open.get()), "and the drawer is open");
    p.drag(130.0, 260.0);
    p.drag(130.0, 380.0);
    assert!(!p.s.read(|| open.get()), "from its start it swipes closed");
}
