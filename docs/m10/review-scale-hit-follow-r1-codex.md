# SCALE-HIT-FOLLOW r1: Codex review (FAIL, two IMPORTANT, class 26)

Run: `SHADCN_RS_AGENT=REVIEW-SH-CODEX GUI_COLD_CHECK=1 cargo test -p primitives --test repro_scale_hit_follow repro_`
(the reviewer's file was deleted; recreate it as `crates/primitives/tests/` regression tests).

## 1. Select drag commits the wrong option (systemic, class 26)

At negative scale or 180 degrees the engine hits `A` and select commits `D`. At 90 degrees it commits `C`.
At positive scale 1.3, releasing exactly at `B`'s leading edge hits `B` and commits `A` (a pure-scale failure at a
row boundary, so it flips a discrete outcome).

Root cause: `local_y` (select.rs ~1278) rebuilds a local y from an unsigned enclosing height, which loses axis
direction and rotation, and its arithmetic can disagree with the engine's inverse transform at a row boundary.
The engine's own inverse transform is at crates/gui/src/interact/shown.rs:285.

Path: select.rs:914 (window point -> row), :934 (commit), :1278 (local_y), interact/shown.rs:285.

## 2. Press outside a rotated nav trigger keeps the panel open (systemic, class 26)

45 degree ancestor rotation, "one" open, press at (172.83, 141.22) misses "two" per the engine but "one" stays open:
the point is outside "two"'s layout box and inside the axis-aligned enclosure that `on_menu` now tests.
Path: interact.rs:2323 (PointerOutside) -> navigation_menu.rs:1029 (dismiss veto) -> :646 (enclosure check);
the enclosure contract is crates/gui/src/layout/frame.rs:59.

## Plausible (not run)

tooltip.rs:668 (cross-trigger check) and context_menu.rs:105 (secondary-press veto) also use enclosing rectangles,
so a rotated ancestor can include points outside the trigger. Menu/dropdown submenu grace (menu.rs:1129) and
splitter family (splitter.rs:740) combine points and boxes from different spaces; inspected only.

## Coverage gaps (both reviewers)

No test goes red if the scroll-button lines (select.rs ~921-925) or the release-outside-painted-list close
(select.rs ~936-942) are reverted under a scaled list.

## Repro (public API), as run by the reviewer

```rust
use gui::app::Scenario;
use gui::list::{ListState, virtual_each_in};
use gui::prelude::*;
use gui::window::Input;
use gui::{Bind, Direction, Positioning, Side, SideAlign, Signal, div};
use primitives::listbox::Bound;
use primitives::select::{Known, Select};
use std::rc::Rc;

fn run(scale: f32, turn: f32, scroll: bool, target: &str, within: f32) -> (Option<String>, bool, Option<String>) {
    let value = Signal::new(None::<String>);
    let open = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            gui::component::once::component(move || {
                let value = Bound::new(gui::component::once::use_model(Bind::default().with_model(value)));
                let open = Bound::new(gui::component::once::use_model(Bind::default().with_model(open)));
                let select = Select::<String, Option<String>>::new(value, open, Direction::Ltr);
                let state = ListState::new(30.0);
                state.fit_rows(Some(if scroll { 70.0 } else { 120.0 }));
                state.hide_scrollbar(true);
                select.set_options(
                    state,
                    Rc::new(|| Rc::new(["A", "B", "C", "D"].map(|x| Known::new(x.to_owned(), Rc::from(x))).to_vec())),
                    false,
                    30.0,
                );
                let viewport = virtual_each_in(
                    &state,
                    select,
                    |i| i,
                    move |row| {
                        let x = ["A", "B", "C", "D"][usize::try_from(row.index_untracked()).unwrap()];
                        select.option(div().named(x).width(100.0).height(30.0), row, x.to_owned())
                    },
                    move |d| select.viewport(d.named("viewport")),
                );
                let overlay = select.content_bound(
                    div().named("list").width(100.0).scale(scale).rotate(turn).child(viewport),
                    || Positioning::Anchored {
                        side: Side::Bottom, align: SideAlign::Start, offset: 4.0,
                        match_width: false, fit_height: false,
                    },
                );
                div().padding(150.0).child(select.trigger_bound(
                    div().named("trigger").width(100.0).height(30.0).child(overlay),
                )).into_element()
            }).into_element()
        },
        600, 500, 1.0,
    ).unwrap();
    s.settle().unwrap();
    let bounds = |s: &Scenario, name| {
        let node = s.last().walk().find(|n| n.name == Some(name)).unwrap();
        gui::testing::window_bounds(s.last(), node)
    };
    let trigger = bounds(&s, "trigger");
    let (x, y) = (trigger.x + 50.0, trigger.y + 15.0);
    s.send(Input::PointerMoved { x, y });
    s.send(Input::MouseDown { x, y });
    s.settle().unwrap();
    assert!(open.get_untracked());
    if scroll {
        let view = bounds(&s, "viewport");
        let before = bounds(&s, target).y - view.y;
        let (x, y) = (view.x + view.width / 2.0, view.y + view.height / 2.0);
        s.send(Input::PointerMoved { x, y });
        s.wheel(30.0);
        s.settle().unwrap();
        assert!(bounds(&s, target).y - bounds(&s, "viewport").y < before);
    }
    let list = bounds(&s, "list");
    let row = bounds(&s, target);
    let (cx, cy) = (list.x + list.width / 2.0, list.y + list.height / 2.0);
    let dx = scale * (row.x + row.width / 2.0 - cx);
    let dy = scale * (row.y + within * row.height - cy);
    let (sin, cos) = turn.to_radians().sin_cos();
    let (x, y) = (cx + cos * dx - sin * dy, cy + sin * dx + cos * dy);
    let frame = s.last();
    let hit = gui::interact::hit(frame, x, y);
    let painted = frame.walk()
        .find(|n| hit.is_some() && frame.index_of(n.id) == hit)
        .and_then(|n| n.name)
        .map(str::to_owned);
    if scale != 0.0 && within == 0.5 {
        assert_eq!(painted.as_deref(), Some(target), "engine hit at ({x}, {y})");
    }
    s.send(Input::PointerMoved { x, y });
    s.send(Input::MouseUp { x, y });
    s.settle().unwrap();
    (value.get_untracked(), open.get_untracked(), painted)
}

#[test]
fn repro_reflection() {
    assert_eq!(run(-1.0, 0.0, false, "A", 0.5), (Some("A".into()), false, Some("A".into())));
}

#[test]
fn repro_quarter_turn() {
    assert_eq!(run(1.0, 90.0, false, "A", 0.5), (Some("A".into()), false, Some("A".into())));
}

#[test]
fn repro_half_turn() {
    assert_eq!(run(1.0, 180.0, false, "A", 0.5), (Some("A".into()), false, Some("A".into())));
}

#[test]
fn repro_subpixel_boundary() {
    for scale in [0.3, 0.5, 0.7, 1.3, 2.0] {
        for within in [-0.01, 0.0, 0.01] {
            let (value, _, hit) = run(scale, 0.0, false, "B", within);
            assert_eq!(value, hit, "scale {scale} and offset {within} rows from B's leading edge");
        }
    }
}

#[test]
fn repro_nav_corner_outside_rotated_trigger() {
    use gui::{Calc, FocusHandle, Origin, deferred};
    use primitives::{Availability, navigation_menu::{NavigationMenu, NavigationMenuItem, NavOptions}};
    let value = Signal::new(Some("one".to_owned()));
    let mut s = Scenario::measuring(move || {
        gui::component::once::component(move || {
            let nav = NavigationMenu::new(value, NavOptions::DEFAULT);
            let items = ["one", "two"].map(|name| {
                gui::component::once::component(move || {
                    let item = NavigationMenuItem::new(nav, name.to_owned());
                    let panel = gui::component::show(move || item.is_open(), move || {
                        deferred(
                            Positioning::Anchored {
                                side: Side::Bottom, align: SideAlign::Start, offset: 0.0,
                                match_width: false, fit_height: false,
                            },
                            item.content(div().width(40.0).child(item.link(
                                div().width(40.0).height(24.0),
                                FocusHandle::new(), true, |()| gui::Dismiss::Close,
                            ))),
                        ).into_element()
                    });
                    item.root(div())
                        .child(item.trigger(div().named(name).width(60.0).height(24.0), Availability::Enabled))
                        .child(panel)
                        .into_element()
                }).into_element()
            });
            div().padding_left(100.0).padding_top(50.0).child(
                div().size(400.0).origin(Origin::At([Calc::px(0.0); 2])).rotate(45.0).child(
                    div().padding(20.0).child(nav.root(div()).child(
                        nav.list(div().display(Display::Flex).gap(10.0)).children(items),
                    )),
                ),
            ).into_element()
        }).into_element()
    }, 600, 500, 1.0).unwrap();
    s.settle().unwrap();
    assert_eq!(value.get_untracked().as_deref(), Some("one"));
    // (116, 13) in wrapper space. "two" occupies (90..150, 20..44).
    let (x, y) = (100.0 + 103.0 * std::f32::consts::FRAC_1_SQRT_2,
                  50.0 + 129.0 * std::f32::consts::FRAC_1_SQRT_2);
    let frame = s.last();
    let two = frame.walk().find(|n| n.name == Some("two")).unwrap();
    assert_ne!(gui::interact::hit(frame, x, y), frame.index_of(two.id));
    s.send(Input::PointerMoved { x, y });
    s.send(Input::MouseDown { x, y });
    s.settle().unwrap();
    assert_eq!(value.get_untracked(), None);
}
```

Observed (before any fix):

```text
repro_half_turn:     left (Some("D"), false, Some("A")) right (Some("A"), false, Some("A"))
repro_quarter_turn:  left (Some("C"), false, Some("A"))
repro_reflection:    left (Some("D"), false, Some("A"))
repro_subpixel_boundary: scale 1.3 and offset 0 rows from B's leading edge: left Some("A") right Some("B")
repro_nav_corner_outside_rotated_trigger: left Some("one") right None
```
