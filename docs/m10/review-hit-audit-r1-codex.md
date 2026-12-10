# HIT-AUDIT r1: Codex review (FAIL, two IMPORTANT) and Claude review (PASS)

Claude (sonnet) found nothing (and did not find these two). Codex repros were run plain and with GUI_COLD_CHECK=1:
`SHADCN_RS_AGENT=REVIEW-HA-CODEX cargo test -p primitives --test repro_hit_audit -- --nocapture` (file deleted; recreate as
regression tests in crates/primitives/tests/hit_audit.rs).

## 1. A scaled hover card stays open after the pointer reaches another card's trigger (classes 26, 37)

Card A scaled 0.5 by its own transform is laid at (100,134)-(300,214) and painted at (150,154)-(250,194). B's trigger
covers (115,142), which is inside A's laid box but outside A's painted shape. B's real hover sets ON_TRIGGER; A's grace
watcher sees it, but the laid-box check in Grace::moved takes precedence and returns None, so A never starts its close
delay. Root cause: a layout rectangle overrides the engine's actual hover result.
Path: hover_card.rs:278 and :136, hover.rs:247 and :296.

## 2. The captured splitter still resizes after its scale becomes zero (class 26)

An actual pointer move still emits a drag event; when the inverse fails, dispatch (interact.rs:2190, shown.rs:530)
supplies fallback coordinates. The captured group passes them to drag_by as valid (splitter.rs:1703), while partners skip
the move if their inverse fails (:1742, :2001): two paths accept different evidence of a valid local point.
A 30 px move after flattening changed [50, 50] to [60, 40].

## Repro (public API)

```rust
use std::{cell::Cell, rc::Rc, time::Duration};

use gui::{Bind, Side, SideAlign, app::Scenario, component::{once, show}, div, prelude::*};
use primitives::{hover_card::{HoverCard, HoverCardOptions}, popper::Popper, presence::Presence};

#[test]
fn another_trigger_inside_the_unpainted_card_box_ends_grace() {
    let cards = Rc::new(Cell::new(None));
    let output = Rc::clone(&cards);
    let mut s = Scenario::measuring(move || {
        let output = Rc::clone(&output);
        once::component(move || {
            let a = HoverCard::new(once::use_model(Bind::default_value(false)), HoverCardOptions::default);
            let b = HoverCard::new(once::use_model(Bind::default_value(false)), HoverCardOptions::default);
            output.set(Some((a, b)));
            div()
                .padding(100.0)
                .child(div().width(80.0).height(30.0)
                    .child(a.trigger(div().width(80.0).height(30.0)))
                    .child(show(
                        move || a.presence() == Presence::Open,
                        move || a.floating(
                            div().width(200.0).height(80.0).scale(0.5),
                            &Popper::DEFAULT.side(Side::Bottom).align(SideAlign::Start).side_offset(4.0),
                        ),
                    )))
                .child(b.trigger(div().margin_top(6.0).width(30.0).height(15.0)))
                .into_element()
        }).into_element()
    }, 800, 600, 1.0).expect("scenario");
    s.settle().expect("settled");
    let (a, b) = cards.get().expect("both cards");
    s.hover(115.0, 115.0);
    s.wait(Duration::from_millis(710));
    s.settle().expect("A opened");
    assert!(a.is_open());

    // A's card is laid at (100, 134)..(300, 214), painted at
    // (150, 154)..(250, 194). B's trigger covers (115, 142).
    for y in 116_u16..=142 {
        s.hover(115.0, f32::from(y));
    }
    s.wait(Duration::from_millis(720));
    s.settle().expect("close and open delays elapsed");
    assert!(b.is_open(), "B's trigger was reached");
    assert!(!a.is_open(), "A should close on reaching B, but A is still open");
}

#[test]
fn splitter_does_not_resize_when_its_captured_group_is_flattened() {
    use gui::{Direction, Display, FocusHandle, Signal, window::Input};
    use primitives::{Availability, splitter::{Constraints, Splitter, SplitterOptions}};

    let scale = Signal::new(1.0);
    let got = Rc::new(Cell::new(None));
    let output = Rc::clone(&got);
    let mut s = Scenario::measuring(move || {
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
            div().child(
                sp.group(div().display(Display::Flex).width(302.0).height(100.0).scale(move || scale.get()))
                    .child(sp.panel(div(), 0))
                    .child(sp.handle(div().width(2.0), 0, Availability::Enabled, FocusHandle::new()))
                    .child(sp.panel(div(), 1)),
            ).into_element()
        }).into_element()
    }, 800, 600, 1.0).expect("scenario");
    s.settle().expect("settled");
    let sp = got.get().expect("splitter");
    s.hover(151.0, 50.0);
    s.send(Input::MouseDown { x: 151.0, y: 50.0 });
    s.settle().expect("capture");
    assert_eq!(sp.dragging(), Some(0));
    s.act("flatten", || scale.set(0.0));
    s.settle().expect("transform committed");
    s.hover(181.0, 50.0);
    s.settle().expect("move while flattened");
    assert_eq!(sp.layout(), vec![50.0, 50.0]);
}
```

Observed before any fix:

```text
A should close on reaching B, but A is still open
splitter_does_not_resize_when_its_captured_group_is_flattened: left: [60.0, 40.0] right: [50.0, 50.0]
```
