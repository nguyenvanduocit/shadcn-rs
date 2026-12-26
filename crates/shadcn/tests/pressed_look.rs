//! Every control answers a finger (D534): it looks different while one
//! presses it, nothing around it moves, and it looks as before once let go.
//! The rule is the engine's (`crates/gui/tests/pressed_look.rs`); this is
//! that each control draws something by it, seen in its pixels.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::time::Duration;

use gui::prelude::*;
use gui::window::Input;
use gui::{Bind, Bounds, Element, PointerKind, Scenario, TouchEvent, TouchPhase, div};
use shadcn::design::Design;
use shadcn::theme::Scheme;
use shadcn::{
    AccordionOptions, ButtonSize, ButtonVariant, CommandItem, CommandSection, MenuItem, Orientation, SectionItem,
    ToggleSize, ToggleVariant, accordion, breadcrumb_link, button, calendar, checkbox, command, command_list,
    dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_trigger, menubar, menubar_content,
    menubar_item, menubar_menu, menubar_trigger, number_field, popover, radio_group, select, slider, switch, tabs,
    tags_input, tags_input_input, toggle,
};

/// A control to press: the page it is on, the name of its node, and what to
/// click first for it to be there.
struct Control {
    name: &'static str,
    first: Option<&'static str>,
    page: fn() -> Element,
}

const fn on(name: &'static str, page: fn() -> Element) -> Control {
    Control {
        name,
        first: None,
        page,
    }
}

fn button_of(variant: ButtonVariant) -> Element {
    button(variant, ButtonSize::Default).child("Save").into_element()
}

fn menu() -> Element {
    let item = |name: &'static str| dropdown_menu_item(name, MenuItem::default()).child(name);
    dropdown_menu()
        .child(dropdown_menu_trigger(
            button(ButtonVariant::Outline, ButtonSize::Default).child("Open"),
        ))
        .child(dropdown_menu_content().child(item("First")).child(item("Second")))
        .into_element()
}

fn choice() -> Element {
    select(Bind::<Option<String>>::default(), |cx| {
        vec![
            cx.value("Pick one"),
            cx.content(|c| vec![c.item("a", "Apple").finish(), c.item("b", "Banana").finish()])
                .finish(),
        ]
    })
    .width(180.0)
    .into_element()
}

fn controls() -> Vec<Control> {
    vec![
        on("button", || button_of(ButtonVariant::Default)),
        on("button", || button_of(ButtonVariant::Destructive)),
        on("button", || button_of(ButtonVariant::Outline)),
        on("button", || button_of(ButtonVariant::Secondary)),
        on("button", || button_of(ButtonVariant::Ghost)),
        on("button", || button_of(ButtonVariant::Link)),
        on("toggle", || {
            toggle(ToggleVariant::Default, ToggleSize::Default)
                .child("Bold")
                .into_element()
        }),
        on("checkbox", || checkbox().into_element()),
        on("switch", || switch().into_element()),
        on("radio-group-item", || {
            radio_group().item("a", |control, _| control).into_element()
        }),
        on("tabs-trigger", || {
            tabs(Bind::default_value("a"), |cx| {
                vec![cx.list(|l| vec![l.trigger("a", "One"), l.trigger("b", "Two")])]
            })
            .into_element()
        }),
        on("select-trigger", choice),
        Control {
            first: Some("select-trigger"),
            ..on("select-item", choice)
        },
        on("slider-thumb", || {
            slider(Orientation::Horizontal)
                .default_value(vec![50.0])
                .width(200.0)
                .into_element()
        }),
        on("accordion-trigger", || {
            accordion(Bind::default_value(None), AccordionOptions::default(), |root| {
                vec![root.item(SectionItem::new("a".to_owned()), |item| {
                    vec![item.trigger("Shipping"), item.content(gui::text("Soon"))]
                })]
            })
            .into_element()
        }),
        on("breadcrumb-link", || breadcrumb_link("Home").into_element()),
        on("calendar-cell-trigger", || calendar().into_element()),
        on("menubar-trigger", || {
            menubar()
                .child(
                    menubar_menu()
                        .child(menubar_trigger("File"))
                        .child(menubar_content().child(menubar_item("New", MenuItem::default()).child("New"))),
                )
                .into_element()
        }),
        Control {
            first: Some("button"),
            ..on("dropdown-menu-item", menu)
        },
        on("increment", || {
            number_field("Age", |parts| {
                parts.input();
                parts.decrement();
                parts.increment();
            })
            .default_value(3.0)
            .into_element()
        }),
        // Its first item is highlighted for the keyboard.
        on("command-item", || {
            let items = ["Hidden", "Calendar"].map(CommandItem::new).into_iter().collect();
            command()
                .child(command_list(
                    std::sync::Arc::new(vec![CommandSection::Items(items)]),
                    |item, row| row.child(item.value.clone()),
                ))
                .width(200.0)
                .into_element()
        }),
        on("tags-input-item-delete", || {
            tags_input(tags_input_input())
                .default_value(vec!["Apple".to_owned()])
                .into_element()
        }),
    ]
}

fn scene(page: fn() -> Element, scheme: Scheme) -> Scenario {
    scene_in(shadcn::VEGA, page, scheme)
}

fn scene_in(design: Design, page: fn() -> Element, scheme: Scheme) -> Scenario {
    let mut s = Scenario::measuring(
        move || {
            let design = design.clone();
            gui::component::once::component(move || {
                shadcn::install(shadcn::Theme::default(), design.clone());
                shadcn::use_theme().update(|t| t.mode = scheme.into());
                div()
                    .size(pct(100.0))
                    .padding(40.0)
                    .display(Display::Flex)
                    .align_items(Align::Start)
                    .child(page())
                    .child(div().named("beside").width(10.0).height(10.0))
            })
            .into_element()
        },
        420,
        420,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a first frame");
    s
}

/// The box of the last node named `name` as it is shown.
fn shown(s: &Scenario, name: &str) -> Option<Bounds> {
    let n = s.last().walk().rfind(|n| n.name == Some(name))?;
    Some(gui::testing::window_bounds(s.last(), n))
}

fn middle(b: Bounds) -> (f32, f32) {
    (b.x + b.width / 2.0, b.y + b.height / 2.0)
}

fn finger(s: &mut Scenario, phase: TouchPhase, (x, y): (f32, f32)) {
    s.send(Input::Touch(TouchEvent::for_test(1, PointerKind::Touch, phase, x, y)));
    s.settle().expect("settled");
}

/// The size of each node, and where what is beside the control is.
type Places = (Vec<(f32, f32)>, Option<Bounds>);

/// The page's pixels, and its layout.
fn seen(s: &mut Scenario) -> (Vec<u8>, Places) {
    let pixels = s.shot(false).expect("read back").data().to_vec();
    let boxes = s.last().walk().map(|n| n.bounds(gui::inspect::OUTSIDE));
    let sizes = boxes.map(|b| (b.width, b.height)).collect();
    (pixels, (sizes, shown(s, "beside")))
}

#[test]
fn every_control_answers_a_finger_and_moves_nothing() {
    let mut silent = Vec::new();
    for scheme in [Scheme::Light, Scheme::Dark] {
        for (k, c) in controls().into_iter().enumerate() {
            let what = format!("{} (#{k}, {scheme:?})", c.name);
            let mut s = scene(c.page, scheme);
            if let Some(first) = c.first {
                let at = middle(shown(&s, first).unwrap_or_else(|| panic!("{what}: no {first}")));
                finger(&mut s, TouchPhase::Started, at);
                finger(&mut s, TouchPhase::Ended, at);
                s.wait(Duration::from_millis(500));
                s.settle().expect("settled");
            }
            let at = middle(shown(&s, c.name).unwrap_or_else(|| panic!("{what}: not there")));
            let (rest, places) = seen(&mut s);
            finger(&mut s, TouchPhase::Started, at);
            // A popup's list may scroll.
            s.wait(gui::gesture::PRESS_SHOWS);
            s.settle().expect("settled");
            let (pressed, now) = seen(&mut s);
            assert_eq!(places, now, "{what}: something moved");
            if pressed == rest {
                silent.push(what.clone());
            }
            finger(&mut s, TouchPhase::Cancelled, at);
            let (after, now) = seen(&mut s);
            assert_eq!(places, now, "{what}: something moved");
            if c.name != "slider-thumb" {
                assert!(after == rest, "{what}: not as it was");
            }
        }
    }
    assert!(silent.is_empty(), "no answer from {silent:?}");
}

/// `active:not-aria-[haspopup]:translate-y-px`: a button goes 1 px down
/// while it is pressed, by a mouse too, and one that opens a popup does not,
/// as the popup is placed by it.
#[test]
fn a_pressed_button_goes_down_but_not_one_that_opens_a_popup() {
    let press = |page: fn() -> Element| {
        let mut s = scene(page, Scheme::Light);
        let at = shown(&s, "button").expect("a button");
        let (x, y) = middle(at);
        s.hover(x, y);
        s.settle().expect("settled");
        s.send(Input::MouseDown { x, y });
        s.settle().expect("settled");
        let down = shown(&s, "button").expect("still there").y - at.y;
        s.send(Input::MouseUp { x, y });
        s.settle().expect("settled");
        (down, shown(&s, "button").expect("still there").y - at.y)
    };
    assert_eq!(press(|| button_of(ButtonVariant::Outline)), (1.0, 0.0));
    assert_eq!(press(menu), (0.0, 0.0));
    let dialog = || {
        popover(button(ButtonVariant::Outline, ButtonSize::Default).child("Open"), |p| {
            p.child("Here")
        })
        .into_element()
    };
    assert_eq!(press(dialog), (0.0, 0.0));
}

/// `active:ring-*`, in some styles: the thumb keeps its ring while it is
/// dragged with the pointer off it.
#[test]
fn a_dragged_thumb_keeps_its_ring_where_the_style_says_so() {
    let page = || {
        slider(Orientation::Horizontal)
            .default_value(vec![50.0])
            .width(200.0)
            .into_element()
    };
    for (design, width) in [(shadcn::VEGA, None), (shadcn::design::NOVA, Some(3.0))] {
        let name = design.name;
        let mut s = scene_in(design, page, Scheme::Light);
        let ring = |s: &Scenario| {
            let thumb = s.last().walk().find(|n| n.name == Some("slider-thumb"));
            thumb.and_then(|n| n.look.ring).map(|r| r.width)
        };
        let (x, y) = middle(shown(&s, "slider-thumb").expect("a thumb"));
        s.hover(x, y);
        s.settle().expect("settled");
        assert!(ring(&s).is_some(), "{name}: the pointer on it");
        s.send(Input::MouseDown { x, y });
        s.send(Input::PointerMoved { x, y: y + 100.0 });
        s.settle().expect("settled");
        assert_eq!(ring(&s), width, "{name}: dragged");
        s.send(Input::MouseUp { x, y: y + 100.0 });
        s.settle().expect("settled");
        assert_eq!(ring(&s), None, "{name}: let go");
    }
}

/// A finger on a toast spreads no stack, where the pointer over one does:
/// what is under the finger would move away.
#[test]
fn a_finger_on_a_toast_leaves_the_stack_as_it_is() {
    let mut s = scene(shadcn::toaster, Scheme::Light);
    s.act("two toasts", || {
        shadcn::toast(shadcn::Toast::new(shadcn::ToastKind::Loading, "First"));
        shadcn::toast(shadcn::Toast::new(shadcn::ToastKind::Loading, "Second").action("Stop", |()| {}));
    });
    s.settle().expect("settled");
    let tops = |s: &Scenario| -> Vec<f32> {
        let toasts = s.last().walk().filter(|n| n.name == Some("toast"));
        toasts.map(|n| n.bounds(gui::inspect::OUTSIDE).y).collect()
    };
    let gathered = tops(&s);
    let front = shown(&s, "toast").expect("a toast");
    for at in [
        (front.x + 30.0, front.bottom() - 10.0),
        (front.right() - 40.0, middle(front).1),
    ] {
        finger(&mut s, TouchPhase::Started, at);
        s.wait(Duration::from_millis(400));
        s.settle().expect("settled");
        assert_eq!(tops(&s), gathered, "a finger at {at:?}");
        finger(&mut s, TouchPhase::Cancelled, at);
    }
    s.hover(front.x + 30.0, front.bottom() - 10.0);
    s.settle().expect("settled");
    assert_ne!(tops(&s), gathered, "the pointer");
}

/// A finger on one item lights that one alone.
#[test]
fn a_finger_on_a_menu_item_lights_no_other() {
    let mut s = scene(menu, Scheme::Light);
    let at = middle(shown(&s, "button").expect("a trigger"));
    finger(&mut s, TouchPhase::Started, at);
    finger(&mut s, TouchPhase::Ended, at);
    s.wait(Duration::from_millis(500));
    s.settle().expect("settled");
    let lit = |s: &Scenario| -> Vec<bool> {
        let items = s.last().walk().filter(|n| n.name == Some("dropdown-menu-item"));
        items.map(|n| n.look.background.is_some_and(|c| c.a > 0.0)).collect()
    };
    let at = middle(shown(&s, "dropdown-menu-item").expect("an item"));
    finger(&mut s, TouchPhase::Started, at);
    s.wait(gui::gesture::PRESS_SHOWS);
    s.settle().expect("settled");
    assert_eq!(lit(&s), [false, true]);
}
