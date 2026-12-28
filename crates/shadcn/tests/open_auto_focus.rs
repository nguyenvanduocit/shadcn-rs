//! Where focus goes as a dialog, a sheet, a drawer and a popover open, on a
//! desktop and on a device pointed at with a finger first, where a focused
//! field raises the keyboard over the panel (D565).

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use accesskit::Role;
use gui::app::Scenario;
use gui::environment::set_touch_primary;
use gui::prelude::*;
use gui::{Element, Signal, TextField, component::once, div};
use shadcn::{
    ButtonSize, ButtonVariant, DrawerDirection, OpenAutoFocus, SheetSide, alert_dialog, button, dialog, drawer, input,
    popover, sheet,
};

type Panel = fn(Signal<bool>, TextField) -> Element;

/// What holds focus once `panel`, with `field` in it, was opened from a
/// button that held it: the field, or the role of the node that does.
#[derive(Debug, PartialEq)]
enum Held {
    Field,
    Other(Role),
}

fn opened(touch: bool, panel: Panel) -> Held {
    let open = Signal::new(false);
    let field = TextField::new("");
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    button(ButtonVariant::Default, ButtonSize::Default)
                        .child("Open")
                        .on_click(move |_| open.set(true)),
                )
                .child(panel(open, field))
        },
        400,
        800,
        1.0,
    )
    .expect("a scenario");
    s.act("the device", || set_touch_primary(touch));
    s.settle().expect("settled");
    let (x, y) = s.locate("Open").expect("the button");
    s.click(x, y);
    s.settle().expect("opened");
    assert!(open.get_untracked(), "it opened");
    let frame = s.last().clone();
    let (focused, tree) = s.read(|| {
        let focused = gui::focus::focused();
        let mut text = gui::text::TextSystem::new();
        (focused, gui::access::tree(&frame, focused, 1.0, "w", &mut text))
    });
    s.act("back to a desktop", || set_touch_primary(false));
    if focused == Some(field.focus.id()) {
        return Held::Field;
    }
    let node = tree.nodes.iter().find(|(id, _)| *id == tree.focus);
    Held::Other(node.expect("the focused node").1.role())
}

fn a_dialog(open: Signal<bool>, field: TextField) -> Element {
    dialog("Name", move |p| p.child(input().field(field)))
        .open(open)
        .into_element()
}

fn a_sheet(open: Signal<bool>, field: TextField) -> Element {
    sheet(SheetSide::Bottom, "Name", move |p| p.child(input().field(field)))
        .open(open)
        .into_element()
}

fn a_drawer(open: Signal<bool>, field: TextField) -> Element {
    drawer(DrawerDirection::Down, "Name", move |p| p.child(input().field(field)))
        .open(open)
        .into_element()
}

fn a_popover(open: Signal<bool>, field: TextField) -> Element {
    popover(div().child("Anchor"), move |p| p.child(input().field(field)))
        .open(open)
        .into_element()
}

#[test]
fn a_panel_opens_on_its_field_and_on_a_touch_device_on_itself() {
    let panels: [(&str, Panel); 4] = [
        ("dialog", a_dialog),
        ("sheet", a_sheet),
        ("drawer", a_drawer),
        ("popover", a_popover),
    ];
    for (name, panel) in panels {
        assert_eq!(opened(false, panel), Held::Field, "{name}, on a desktop");
        assert_eq!(opened(true, panel), Held::Other(Role::Dialog), "{name}, on a phone");
    }
}

#[test]
fn an_alert_dialog_opens_on_cancel_or_else_its_field_on_every_device() {
    let with_cancel: Panel = |open, field| {
        alert_dialog("Rename", move |p| {
            p.child(input().field(field)).footer(|f| f.cancel("Cancel"))
        })
        .open(open)
        .into_element()
    };
    let field_alone: Panel = |open, field| {
        alert_dialog("Rename", move |p| p.child(input().field(field)))
            .open(open)
            .into_element()
    };
    for touch in [false, true] {
        assert_eq!(opened(touch, with_cancel), Held::Other(Role::Button), "touch {touch}");
        assert_eq!(opened(touch, field_alone), Held::Field, "touch {touch}");
    }
}

#[test]
fn a_dialog_may_ask_for_its_first_field_everywhere_or_keep_focus() {
    let first: Panel = |open, field| {
        dialog("Name", move |p| p.child(input().field(field)))
            .open_auto_focus(OpenAutoFocus::First)
            .open(open)
            .into_element()
    };
    let keep: Panel = |open, field| {
        dialog("Name", move |p| p.child(input().field(field)))
            .modal(false)
            .open_auto_focus(OpenAutoFocus::Keep)
            .open(open)
            .into_element()
    };
    let trapped_keep: Panel = |open, field| {
        dialog("Name", move |p| p.child(input().field(field)))
            .open_auto_focus(OpenAutoFocus::Keep)
            .open(open)
            .into_element()
    };
    for touch in [false, true] {
        assert_eq!(opened(touch, first), Held::Field, "first, touch {touch}");
        assert_eq!(
            opened(touch, keep),
            Held::Other(Role::Button),
            "the button keeps it, touch {touch}"
        );
    }
    // A modal traps focus, so it takes what is held outside it.
    assert_eq!(opened(false, trapped_keep), Held::Field);
    assert_eq!(opened(true, trapped_keep), Held::Other(Role::Dialog));
}

/// An app that focuses its own field as the panel mounts (a comment sheet)
/// keeps that focus on every device.
#[test]
fn a_field_the_app_focuses_itself_keeps_focus() {
    fn focusing(field: TextField) -> impl IntoElement {
        once::component(move || {
            gui::on_mounted(move || field.focus.focus());
            div().child(input().field(field))
        })
    }
    let panels: [(&str, Panel); 3] = [
        ("sheet", |open, field| {
            sheet(SheetSide::Bottom, "Comment", move |p| p.child(focusing(field)))
                .open(open)
                .into_element()
        }),
        ("drawer", |open, field| {
            drawer(DrawerDirection::Down, "Comment", move |p| p.child(focusing(field)))
                .open(open)
                .into_element()
        }),
        ("popover", |open, field| {
            popover(div().child("Anchor"), move |p| p.child(focusing(field)))
                .open(open)
                .into_element()
        }),
    ];
    for (name, panel) in panels {
        for touch in [false, true] {
            assert_eq!(opened(touch, panel), Held::Field, "{name}, touch {touch}");
        }
    }
}
