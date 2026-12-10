//! HIT-AUDIT (failure class 26, a second path to one judgement): the places
//! of primitives that put a pointer in one space against a box in another,
//! under a scaled or turned ancestor, tried to fail. A submenu's grace area
//! (menu), a splitter family's reach across groups (splitter), and the
//! hover and hover card's bounds tests.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a scenario that cannot run, or a node not found, is a failed test"
)]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::app::Scenario;
use gui::component::once;
use gui::prelude::*;
use gui::window::Input;
use gui::{
    Axis, Bind, Bounds, Direction, Dismiss, Div, Element, FocusHandle, Origin, Positioning, Side, SideAlign, Signal,
    deferred, div, pct, text,
};
use primitives::hover_card::{HoverCard, HoverCardOptions};
use primitives::menu::{GRACE, Menu, MenuOptions};
use primitives::popper::Popper;
use primitives::presence::Presence;
use primitives::splitter::{Constraints, HandleState, Splitter, SplitterOptions};
use primitives::{Availability, Item};

type Held<T> = Rc<Cell<Option<T>>>;

fn settled(f: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(f, 800, 600, 1.0).expect("a scenario");
    s.check_cold(true);
    s.settle().expect("settled");
    s
}

fn bounds(s: &Scenario, name: &str) -> Bounds {
    s.last()
        .walk()
        .find(|n| n.name == Some(name))
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .unwrap_or_else(|| panic!("{name} is laid out"))
}

fn pointer(s: &mut Scenario, input: Input) {
    s.send(input);
    s.settle().expect("settled");
}

fn hover(s: &mut Scenario, x: f32, y: f32) {
    s.hover(x, y);
    s.settle().expect("settled");
}

fn wait(s: &mut Scenario, ms: u64) {
    s.wait(Duration::from_millis(ms));
    s.settle().expect("settled");
}

fn focused(s: &mut Scenario, h: FocusHandle) -> bool {
    s.read(gui::focus::focused) == Some(h.id())
}

// ---------------------------------------------------------------------
// Menu: a submenu's grace area
// ---------------------------------------------------------------------

/// How the whole menu is moved in the window.
#[derive(Clone, Copy, Debug)]
enum Moved {
    Scale(f32),
    /// A turn by this many degrees about the centre.
    Turn(f32),
}

impl Moved {
    fn on(self, d: Div) -> Div {
        match self {
            Self::Scale(k) => d.scale(k),
            Self::Turn(deg) => d.rotate(deg),
        }
    }
}

/// Where a row was placed (its layout rectangle and the way to the window).
type Spot = Rc<Cell<Option<gui::Placed>>>;

fn menu_row(name: &str, spot: Option<&Spot>) -> Div {
    let mut marker = div().size(pct(100.0));
    if let Some(spot) = spot {
        let spot = Rc::clone(spot);
        marker = marker.on_measured(move |p| spot.set(Some(*p)));
    }
    div()
        .width(140.0)
        .height(24.0)
        .child(marker.child(text(name.to_owned())))
}

fn menu_item(menu: Menu, name: &str, focus: FocusHandle, spot: Option<&Spot>) -> Element {
    menu.item(
        menu_row(name, spot),
        Item::new((), focus).label(name.to_owned()),
        |()| Dismiss::Close,
    )
    .into_element()
}

/// The centre of a row as painted in the window.
fn painted_centre(s: &mut Scenario, spot: &Spot) -> (f32, f32) {
    let placed = spot.get().expect("the row was placed");
    let b = s.read(|| placed.to_painted_window()).expect("the row is in the window");
    (b.x + b.width / 2.0, b.y + b.height / 2.0)
}

struct Subs {
    sub_open: Signal<bool>,
    below: FocusHandle,
    more: Spot,
    below_spot: Spot,
    child: Spot,
}

/// A root menu of "First", a sub trigger "More" (its submenu "Child", "Kid"),
/// "Below" and "Last", the whole page in a box moved by `moved`.
fn moved_submenu(moved: Moved) -> (Scenario, Subs) {
    let sub_open = Signal::new(false);
    let root_items = [(); 3].map(|()| FocusHandle::new());
    // Tall enough that "Below", wherever the transform puts it, is within the submenu's height.
    let sub_items = [(); 6].map(|()| FocusHandle::new());
    let (more_spot, below_spot, child_spot) = (Spot::default(), Spot::default(), Spot::default());
    let spots = (Rc::clone(&more_spot), Rc::clone(&below_spot), Rc::clone(&child_spot));
    let s = settled(move || {
        let (more_spot, below_spot, child_spot) = spots.clone();
        gui::component::once::component(move || {
            let menu = Menu::new(Signal::new(true), MenuOptions::DEFAULT);
            let (more_spot, below_spot, child_spot) = (more_spot.clone(), below_spot.clone(), child_spot.clone());
            let inner = div().padding(20.0).child(gui::component::show(
                move || menu.is_open(),
                move || {
                    let (more_spot, below_spot, child_spot) =
                        (more_spot.clone(), below_spot.clone(), child_spot.clone());
                    let sub = menu.submenu(sub_open);
                    let more = div()
                        .child(sub.sub_trigger(menu_row("More", Some(&more_spot)), "More", Availability::Enabled))
                        .child(gui::component::show(
                            move || sub.is_open(),
                            move || {
                                let child_spot = child_spot.clone();
                                let panel = sub.content(
                                    div().width(160.0).children(
                                        ["Child", "Kid", "Kin", "Kit", "Kip", "Kex"]
                                            .into_iter()
                                            .zip(sub_items)
                                            .map(|(n, f)| menu_item(sub, n, f, (n == "Child").then_some(&child_spot))),
                                    ),
                                );
                                gui::deferred_at(
                                    move || Positioning::Anchored {
                                        side: sub.sub_side(),
                                        align: SideAlign::Start,
                                        offset: 0.0,
                                        match_width: false,
                                        fit_height: false,
                                    },
                                    panel,
                                )
                                .placement(sub.placed())
                            },
                        ));
                    deferred(
                        Positioning::Anchored {
                            side: Side::Bottom,
                            align: SideAlign::Start,
                            offset: 0.0,
                            match_width: false,
                            fit_height: false,
                        },
                        menu.content(
                            moved
                                .on(div().width(160.0))
                                .child(menu_item(menu, "First", root_items[0], None))
                                .child(more)
                                .child(menu_item(menu, "Below", root_items[1], Some(&below_spot)))
                                .child(menu_item(menu, "Last", root_items[2], None)),
                        ),
                    )
                    .placement(menu.placed())
                },
            ));
            inner.into_element()
        })
        .into_element()
    });
    (
        s,
        Subs {
            sub_open,
            below: root_items[1],
            more: more_spot,
            below_spot,
            child: child_spot,
        },
    )
}

/// Leaving "More" for the submenu: a move that passes "Below" toward it
/// stays in the grace area, so the submenu stays and "Below" takes no
/// highlight; a move the other way is none.
fn grace_toward_submenu_holds(moved: Moved) {
    let (mut s, m) = moved_submenu(moved);
    let (x, y) = painted_centre(&mut s, &m.more);
    hover(&mut s, x, y);
    wait(&mut s, 120);
    assert!(
        m.sub_open.get_untracked(),
        "{moved:?}: the pointer rested on the sub trigger"
    );
    let (cx, _) = painted_centre(&mut s, &m.child);
    let (_, by) = painted_centre(&mut s, &m.below_spot);
    // A fifth of the way to the submenu along the trigger's row, then down.
    let (tx, ty) = (x + 0.2 * (cx - x), by);
    hover(&mut s, tx, ty);
    assert!(
        m.sub_open.get_untracked(),
        "{moved:?}: in the grace area the submenu stays"
    );
    assert!(
        !focused(&mut s, m.below),
        "{moved:?}: and the item passed takes no highlight"
    );
    wait(&mut s, u64::try_from(GRACE.as_millis()).expect("ms"));
    hover(&mut s, tx + 0.5, ty);
    assert!(
        focused(&mut s, m.below),
        "{moved:?}: after the grace time the item under the pointer is highlighted"
    );
    assert!(!m.sub_open.get_untracked(), "{moved:?}: and the submenu closes");
}

#[test]
fn a_submenus_grace_area_holds_in_an_unmoved_menu() {
    grace_toward_submenu_holds(Moved::Scale(1.0));
}

#[test]
fn a_submenus_grace_area_holds_in_a_scaled_menu() {
    for k in [0.5, 2.0, -1.0] {
        grace_toward_submenu_holds(Moved::Scale(k));
    }
}

#[test]
fn a_submenus_grace_area_holds_in_a_turned_menu() {
    grace_toward_submenu_holds(Moved::Turn(180.0));
}

// ---------------------------------------------------------------------
// Hover card: the grace area between a trigger and its card
// ---------------------------------------------------------------------

/// A hover card whose trigger (80 x 30, at (100, 100) padding) is shaped by
/// `trigger_shape` and whose card (200 x 80, on its own layer, "card") by
/// `card_shape`.
fn hover_card_page(trigger_shape: fn(Div) -> Div, card_shape: fn(Div) -> Div) -> (Scenario, HoverCard) {
    let got: Held<HoverCard> = Rc::default();
    let sink = Rc::clone(&got);
    let s = settled(move || {
        let sink = Rc::clone(&sink);
        once::component(move || {
            let card = HoverCard::new(once::use_model(Bind::default_value(false)), HoverCardOptions::default);
            sink.set(Some(card));
            // The anchor holds the trigger alone: the card is placed by it.
            let anchor = div()
                .margin_left(100.0)
                .margin_top(100.0)
                .width(80.0)
                .height(30.0)
                .child(card.trigger(div().width(80.0).height(30.0).child(text("@user"))))
                .child(gui::component::show(
                    move || card.presence() == Presence::Open,
                    move || {
                        card.floating(
                            card_shape(div().named("card").width(200.0).height(80.0)),
                            &Popper::DEFAULT.side_offset(4.0),
                        )
                    },
                ));
            // Not the window's root, which the window sizes.
            div().child(trigger_shape(anchor)).into_element()
        })
        .into_element()
    });
    (s, got.get().expect("the card"))
}

fn glide(s: &mut Scenario, from: (f32, f32), to: (f32, f32)) {
    const STEPS: u16 = 40;
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    for i in 1..=STEPS {
        let k = f32::from(i) / f32::from(STEPS);
        s.hover(from.0 + dx * k, from.1 + dy * k);
    }
    s.settle().expect("settled");
}

const TRIGGER_CENTRE: (f32, f32) = (140.0, 115.0);

/// Open the card from the trigger and take the pointer to `to`, then far
/// away: past its close delay the card is closed. Where `to` lies in neither
/// the trigger nor the card as painted, the pointer left both.
fn crossing_then_away_closes(
    trigger_shape: fn(Div) -> Div,
    card_shape: fn(Div) -> Div,
    to: impl Fn(&Scenario) -> (f32, f32),
) -> bool {
    let (mut s, card) = hover_card_page(trigger_shape, card_shape);
    hover(&mut s, TRIGGER_CENTRE.0, TRIGGER_CENTRE.1);
    wait(&mut s, 710);
    assert!(card.is_open(), "the pointer rested on the trigger");
    let to = to(&s);
    glide(&mut s, TRIGGER_CENTRE, to);
    glide(&mut s, to, (700.0, 550.0));
    wait(&mut s, 400);
    !card.is_open()
}

#[test]
fn a_hover_card_closes_after_the_pointer_left_a_card_shrunk_to_its_centre_and_went_away() {
    // The card is laid at (100, 134) to (300, 214) and painted at half
    // size: (150, 154) to (250, 194). (110, 140) is in its laid box only.
    assert!(
        crossing_then_away_closes(
            |d| d,
            |d| d.scale(0.5),
            |s| {
                let b = bounds(s, "card");
                (b.x + 10.0, b.y + 6.0)
            }
        ),
        "the pointer went through the laid box of a card not painted there"
    );
}

#[test]
fn a_hover_card_closes_after_the_pointer_left_a_turned_trigger_into_the_corner_of_its_enclosure() {
    // A trigger turned 45 degrees about its centre is a diamond; (+30, -30) from its centre is in the
    // enclosure of it and off it.
    assert!(
        crossing_then_away_closes(
            |d| d.rotate(45.0),
            |d| d,
            |_| (TRIGGER_CENTRE.0 + 30.0, TRIGGER_CENTRE.1 - 30.0)
        ),
        "the pointer was in the enclosure of a trigger it had left"
    );
}

/// Card A, shrunk by its own transform to half size, is laid at (100, 134)
/// to (300, 214) and painted at (150, 154) to (250, 194). B's trigger covers
/// (115, 142): in A's laid box, off what is painted. The pointer reaching B
/// is a hover B's trigger reports; a laid rectangle does not outweigh it.
#[test]
fn another_trigger_inside_the_unpainted_box_of_a_shrunk_card_ends_its_grace() {
    let cards: Held<(HoverCard, HoverCard)> = Rc::default();
    let output = Rc::clone(&cards);
    let mut s = settled(move || {
        let output = Rc::clone(&output);
        once::component(move || {
            let a = HoverCard::new(once::use_model(Bind::default_value(false)), HoverCardOptions::default);
            let b = HoverCard::new(once::use_model(Bind::default_value(false)), HoverCardOptions::default);
            output.set(Some((a, b)));
            div()
                .padding(100.0)
                .child(
                    div()
                        .width(80.0)
                        .height(30.0)
                        .child(a.trigger(div().width(80.0).height(30.0)))
                        .child(gui::component::show(
                            move || a.presence() == Presence::Open,
                            move || {
                                a.floating(
                                    div().width(200.0).height(80.0).scale(0.5),
                                    &Popper::DEFAULT
                                        .side(Side::Bottom)
                                        .align(SideAlign::Start)
                                        .side_offset(4.0),
                                )
                            },
                        )),
                )
                .child(b.trigger(div().margin_top(6.0).width(30.0).height(15.0)))
                .into_element()
        })
        .into_element()
    });
    let (a, b) = cards.get().expect("both cards");
    hover(&mut s, 115.0, 115.0);
    wait(&mut s, 710);
    assert!(a.is_open(), "A opened");
    for y in 116_u16..=142 {
        s.hover(115.0, f32::from(y));
    }
    s.settle().expect("settled");
    wait(&mut s, 720);
    assert!(b.is_open(), "B's trigger was reached");
    assert!(!a.is_open(), "A closes on the pointer reaching B");
}

/// The control of the two above: the same card, the pointer going to the
/// far corner at once, closes it.
#[test]
fn a_hover_card_closes_when_the_pointer_goes_straight_away() {
    assert!(crossing_then_away_closes(|d| d, |d| d, |_| (700.0, 550.0)));
    assert!(crossing_then_away_closes(|d| d.rotate(45.0), |d| d, |_| (700.0, 550.0)));
}

// ---------------------------------------------------------------------
// Splitter family
// ---------------------------------------------------------------------

/// A drag of a group whose scale goes to 0 under it has no local point: it
/// moves nothing (the event's own x and y are a fallback of dispatch, not a
/// point of the flattened group).
#[test]
fn a_splitter_does_not_resize_when_its_pressed_group_is_flattened() {
    let scale = Signal::new(1.0);
    let got: Held<Splitter> = Rc::default();
    let output = Rc::clone(&got);
    let mut s = settled(move || {
        let output = Rc::clone(&output);
        once::component(move || {
            let sp = Splitter::new(
                once::use_model(Bind::default_value(vec![50.0, 50.0])),
                SplitterOptions::default,
                Direction::Ltr,
            );
            output.set(Some(sp));
            sp.register(0, Constraints::default());
            sp.register(1, Constraints::default());
            div()
                .child(
                    sp.group(
                        div()
                            .display(Display::Flex)
                            .width(302.0)
                            .height(100.0)
                            .scale(move || scale.get()),
                    )
                    .child(sp.panel(div(), 0))
                    .child(sp.handle(div().width(2.0), 0, Availability::Enabled, FocusHandle::new()))
                    .child(sp.panel(div(), 1)),
                )
                .into_element()
        })
        .into_element()
    });
    let sp = got.get().expect("splitter");
    s.hover(151.0, 50.0);
    s.send(Input::MouseDown { x: 151.0, y: 50.0 });
    s.settle().expect("captured");
    assert_eq!(sp.dragging(), Some(0));
    s.act("flatten", || scale.set(0.0));
    s.settle().expect("flattened");
    s.hover(181.0, 50.0);
    s.settle().expect("moved while flattened");
    assert_eq!(sp.layout(), vec![50.0, 50.0], "a flattened group moves nothing");
    s.send(Input::MouseUp { x: 181.0, y: 50.0 });
    s.settle().expect("released");
    assert_eq!(sp.dragging(), None, "and the release still ends the drag");
}

/// A horizontal group of two panels (604 x 202); the second holds, inside a
/// box scaled `scale` about its centre, a vertical group of two.
fn scaled_family(held: &Held<(Splitter, Splitter)>, scale: f32, corner: bool) -> Element {
    let held = Rc::clone(held);
    once::component(move || {
        let outer = Splitter::new(
            once::use_model(Bind::default_value(vec![50.0, 50.0])),
            SplitterOptions::default,
            Direction::Ltr,
        );
        outer.register(0, Constraints::default());
        outer.register(1, Constraints::default());
        let held = Rc::clone(&held);
        let inner = once::component(move || {
            let inner = Splitter::new(
                once::use_model(Bind::default_value(vec![50.0, 50.0])),
                || SplitterOptions::default().orientation(Axis::Vertical),
                Direction::Ltr,
            );
            inner.register(0, Constraints::default());
            inner.register(1, Constraints::default());
            held.set(Some((outer, inner)));
            let focus = FocusHandle::new();
            inner
                .group(
                    div()
                        .named("inner")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .width(pct(100.0))
                        .height(pct(100.0)),
                )
                .child(inner.panel(div().named("q0"), 0))
                .child(inner.handle(div().named("inner-handle").height(2.0), 0, Availability::Enabled, focus))
                .child(inner.panel(div().named("q1"), 1))
                .into_element()
        })
        .into_element();
        let panel0 = outer.panel(div().named("p0").flex(Flex::grow(1.0)), 0);
        let scaled = div().named("scaled").size(pct(100.0)).child(inner);
        // A negative scale stands for a half turn (the same map).
        let mut scaled = if scale < 0.0 {
            scaled.rotate(180.0)
        } else {
            scaled.scale(scale)
        };
        if corner {
            scaled = scaled.origin(Origin::At([gui::Calc::px(0.0); 2]));
        }
        let panel1 = outer.panel(div().named("p1").flex(Flex::grow(1.0)).child(scaled), 1);
        let focus = FocusHandle::new();
        outer
            .group(div().named("outer").display(Display::Flex).width(604.0).height(202.0))
            .child(panel0)
            .child(outer.handle(div().named("outer-handle").width(2.0), 0, Availability::Enabled, focus))
            .child(panel1)
            .into_element()
    })
    .into_element()
}

/// The window point whose layout point in the scaled box is `(lx, ly)`:
/// the box scales about its centre, or its top left corner.
fn painted(scaled: Bounds, scale: f32, corner: bool, (lx, ly): (f32, f32)) -> (f32, f32) {
    let (cx, cy) = if corner {
        (scaled.x, scaled.y)
    } else {
        (scaled.x + scaled.width / 2.0, scaled.y + scaled.height / 2.0)
    };
    (cx + (lx - cx) * scale, cy + (ly - cy) * scale)
}

fn scaled_family_scenario(scale: f32) -> (Scenario, Splitter, Splitter, (f32, f32)) {
    let held: Held<(Splitter, Splitter)> = Rc::default();
    let h = Rc::clone(&held);
    let mut s = settled(move || div().child(scaled_family(&h, scale, false)).into_element());
    let (outer, inner) = held.get().expect("made");
    let o = bounds(&s, "outer-handle");
    let scaled = bounds(&s, "scaled");
    // The point inside the scaled box whose layout position is 3 px beyond
    // the outer handle: what the pointer would be if the outer handle's
    // space were the inner group's. Where it is painted lies far from the
    // handle, well inside the scaled box.
    let at = painted(scaled, scale, false, (o.x + o.width + 3.0, o.y + o.height / 2.0));
    pointer(
        &mut s,
        Input::PointerMoved {
            x: at.0 - 40.0,
            y: at.1,
        },
    );
    pointer(&mut s, Input::PointerMoved { x: at.0, y: at.1 });
    (s, outer, inner, at)
}

#[test]
fn a_group_in_a_scaled_panel_does_not_reach_the_handle_of_the_group_around_it() {
    let (_s, outer, _inner, _at) = scaled_family_scenario(0.5);
    assert_eq!(
        outer.handle_state(0),
        HandleState::Inactive,
        "the pointer is 70 window px from the outer handle: the inner group's layout space is not the outer's"
    );
}

#[test]
fn a_press_in_a_scaled_or_turned_panel_drags_nothing_of_the_group_around_it() {
    for scale in [-1.0, 0.5] {
        let (mut s, outer, inner, at) = scaled_family_scenario(scale);
        pointer(&mut s, Input::MouseDown { x: at.0, y: at.1 });
        assert_eq!(
            outer.dragging(),
            None,
            "the outer handle is not under the press (scale {scale})"
        );
        // (The press is on the inner group's own handle, in the middle.)
        assert_eq!(inner.dragging(), Some(0));
        pointer(&mut s, Input::MouseUp { x: at.0, y: at.1 });
    }
}

/// A press where the two groups cross drags both: the partner moves by the
/// pointer's travel in its own space, not in the pressed group's, which
/// the scaled box doubles.
#[test]
fn a_crossing_drag_moves_the_partner_by_the_travel_in_its_own_space() {
    let held: Held<(Splitter, Splitter)> = Rc::default();
    let h = Rc::clone(&held);
    let mut s = settled(move || div().child(scaled_family(&h, 0.5, true)).into_element());
    let (outer, inner) = held.get().expect("made");
    let o = bounds(&s, "outer-handle");
    let scaled = bounds(&s, "scaled");
    let ih = bounds(&s, "inner-handle");
    let (px, py) = painted(scaled, 0.5, true, (ih.x, ih.y));
    assert!(
        (px - (o.x + o.width)).abs() < 0.01,
        "the scaled box starts at the outer handle's end"
    );
    // On the inner handle (painted 1 px tall), 2 px from the outer one.
    let (x, y) = (px + 2.0, py + 0.5);
    let (start_x, start_y) = (outer.layout()[0], inner.layout()[0]);
    pointer(&mut s, Input::PointerMoved { x, y });
    pointer(&mut s, Input::MouseDown { x, y });
    for d in [6.0, 12.0, 18.0, 24.0, 30.0] {
        pointer(&mut s, Input::PointerMoved { x: x + d, y: y + d });
    }
    assert_eq!(outer.dragging(), Some(0));
    assert_eq!(inner.dragging(), Some(0));
    let (ol, il) = (outer.layout(), inner.layout());
    let room_x = 604.0 - 2.0;
    let room_y = 202.0 - 2.0;
    assert!(
        (ol[0] - (start_x + 30.0 / room_x * 100.0)).abs() < 1e-3,
        "30 window px along the outer's axis: {ol:?} from {start_x}"
    );
    assert!(
        (il[0] - (start_y + 60.0 / room_y * 100.0)).abs() < 1e-3,
        "30 window px, 60 in the scaled box's own: {il:?}"
    );
    pointer(
        &mut s,
        Input::MouseUp {
            x: x + 30.0,
            y: y + 30.0,
        },
    );
}
