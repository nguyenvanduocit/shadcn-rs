//! Composer elements, as a user meets them: what they see, what the reader hears, what a press does.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]

mod support;

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use chatcn::composer::{SendButtonProps, SendStatus, send_button};
use gui::Signal;
use gui::prelude::*;
use support::*;

/// The state a send-button test drives, and how many sends and stops it saw.
#[derive(Clone, Default)]
struct Rig {
    state: Rc<OnceCell<(Signal<SendStatus>, Signal<bool>)>>,
    sends: Rc<Cell<u32>>,
    stops: Rc<Cell<u32>>,
}

impl Rig {
    fn mount(&self, empty: bool) -> gui::Scenario {
        let rig = self.clone();
        mount(move || {
            let status = Signal::new(SendStatus::Idle);
            let is_empty = Signal::new(empty);
            // A cold rebuild runs this again; the first instance's signals are the ones the test drives.
            rig.state.get_or_init(|| (status, is_empty));
            let (sends, stops) = (rig.sends, rig.stops);
            gui::div().padding(40.0).child(send_button(
                SendButtonProps::default()
                    .status(move || status.get())
                    .empty(move || is_empty.get())
                    .on_send(move || sends.set(sends.get().saturating_add(1)))
                    .on_stop(move || stops.set(stops.get().saturating_add(1))),
            ))
        })
    }

    fn status(&self) -> Signal<SendStatus> {
        self.state.get().expect("mounted").0
    }

    fn empty(&self) -> Signal<bool> {
        self.state.get().expect("mounted").1
    }
}

fn the_button(s: &mut gui::Scenario) -> Heard {
    with_role(s, "Button").into_iter().next().expect("a button")
}

#[test]
fn send_button_is_named_send_and_a_press_sends() {
    let rig = Rig::default();
    let mut s = rig.mount(false);
    let b = the_button(&mut s);
    assert_eq!(b.label.as_deref(), Some("Send message"));
    assert!(!b.disabled);
    assert!(has(&s, "send-glyph-arrow"));
    click(&mut s, "send-button");
    assert_eq!(rig.sends.get(), 1);
    assert_eq!(rig.stops.get(), 0);
}

#[test]
fn send_button_with_nothing_to_send_is_unavailable_but_focusable_and_sends_nothing() {
    let rig = Rig::default();
    let mut s = rig.mount(true);
    assert!(the_button(&mut s).disabled, "aria-disabled while empty");
    click(&mut s, "send-button");
    assert_eq!(rig.sends.get(), 0, "an empty composer does not send");
    press(&mut s, gui::NamedKey::Tab);
    assert!(
        s.read(gui::focus::focused).is_some(),
        "it still takes focus, so a reader can find it and hear why it is off"
    );
    act(&mut s, || rig.empty().set(false));
    assert!(!the_button(&mut s).disabled);
    click(&mut s, "send-button");
    assert_eq!(rig.sends.get(), 1);
}

#[test]
fn send_button_while_streaming_is_stop_and_a_press_stops() {
    let rig = Rig::default();
    let mut s = rig.mount(true);
    act(&mut s, || rig.status().set(SendStatus::Submitting));
    let b = the_button(&mut s);
    assert_eq!(b.label.as_deref(), Some("Sending, press to stop"));
    assert!(!b.disabled, "an empty composer can still stop a run");
    assert!(has(&s, "send-glyph-spinner"));
    act(&mut s, || rig.status().set(SendStatus::Streaming));
    assert_eq!(the_button(&mut s).label.as_deref(), Some("Stop generating"));
    assert!(has(&s, "send-glyph-stop"));
    click(&mut s, "send-button");
    assert_eq!(rig.stops.get(), 1);
    assert_eq!(rig.sends.get(), 0);
}

#[test]
fn send_button_keeps_its_box_in_every_state_and_swaps_only_its_glyph() {
    let rig = Rig::default();
    let mut s = rig.mount(false);
    let first = bounds(&s, "send-button").expect("the button");
    for status in [SendStatus::Submitting, SendStatus::Streaming, SendStatus::Idle] {
        act(&mut s, || rig.status().set(status));
        step(&mut s, 400);
        assert_eq!(bounds(&s, "send-button"), Some(first), "{status:?} moves nothing");
        let live = ["send-glyph-arrow", "send-glyph-spinner", "send-glyph-stop"]
            .iter()
            .filter(|n| has(&s, n))
            .count();
        assert_eq!(live, 1, "{status:?}: the old glyph has left once its exit played");
    }
}
