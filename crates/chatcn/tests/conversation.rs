//! Conversation elements, as a user meets them: what they see, what the reader hears, and when.

#![expect(clippy::expect_used, reason = "a rig that did not mount fails the test")]

mod support;

use std::cell::OnceCell;
use std::rc::Rc;

use chatcn::conversation::{ThinkingIndicatorProps, ThinkingVariant, thinking_indicator};
use gui::Signal;
use gui::prelude::*;
use support::*;

/// A thinking indicator whose `active` and label the test drives; it starts idle.
#[derive(Clone, Default)]
struct Rig {
    state: Rc<OnceCell<(Signal<bool>, Signal<String>)>>,
}

impl Rig {
    fn mount(&self, variant: ThinkingVariant) -> gui::Scenario {
        let rig = self.clone();
        mount(move || {
            let active = Signal::new(false);
            let label = Signal::new("Thinking".to_owned());
            // A cold rebuild runs this again; the first instance's signals are the ones the test drives.
            rig.state.get_or_init(|| (active, label));
            gui::div().padding(20.0).child(thinking_indicator(
                ThinkingIndicatorProps::default()
                    .variant(variant)
                    .active(move || active.get())
                    .label(move || label.get()),
            ))
        })
    }

    fn active(&self) -> Signal<bool> {
        self.state.get().expect("mounted").0
    }

    fn label(&self) -> Signal<String> {
        self.state.get().expect("mounted").1
    }
}

#[test]
fn thinking_indicator_shows_nothing_for_a_reply_faster_than_its_delay() {
    let rig = Rig::default();
    let mut s = rig.mount(ThinkingVariant::Label);
    act(&mut s, || rig.active().set(true));
    step(&mut s, 200);
    assert!(!has(&s, "thinking-shown"), "not yet at 200 ms");
    act(&mut s, || rig.active().set(false));
    for _ in 0..10 {
        step(&mut s, 100);
        assert!(!has(&s, "thinking-shown"), "a 200 ms reply never flashes it");
    }
}

#[test]
fn thinking_indicator_appears_at_its_delay_and_holds_its_minimum() {
    let rig = Rig::default();
    let mut s = rig.mount(ThinkingVariant::Label);
    act(&mut s, || rig.active().set(true));
    step(&mut s, 299);
    assert!(!has(&s, "thinking-shown"), "hidden until 300 ms");
    step(&mut s, 2);
    assert!(has(&s, "thinking-shown"), "shown at 300 ms");
    assert!(shows(&s, "Thinking"));
    // The reply lands at 350 ms; it stays 400 ms from when it showed, to 701 ms.
    step(&mut s, 49);
    act(&mut s, || rig.active().set(false));
    step(&mut s, 349);
    assert!(has(&s, "thinking-shown"), "it holds its minimum, so it does not blink");
    step(&mut s, 2);
    assert!(!has(&s, "thinking-shown"), "gone once the minimum is over");
}

#[test]
fn thinking_indicator_turned_back_on_while_holding_stays_without_a_new_delay() {
    let rig = Rig::default();
    let mut s = rig.mount(ThinkingVariant::Label);
    act(&mut s, || rig.active().set(true));
    step(&mut s, 400);
    act(&mut s, || rig.active().set(false));
    step(&mut s, 100);
    act(&mut s, || rig.active().set(true));
    step(&mut s, 1_000);
    assert!(has(&s, "thinking-shown"), "a second step of the same run keeps it up");
}

#[test]
fn thinking_indicator_region_is_always_mounted_and_announces_politely() {
    let rig = Rig::default();
    let mut s = rig.mount(ThinkingVariant::Motif);
    assert!(
        has(&s, "thinking-indicator"),
        "the live region exists before it has anything to say"
    );
    let region = with_role(&mut s, "Status");
    assert_eq!(region.len(), 1, "one status region");
    act(&mut s, || rig.active().set(true));
    step(&mut s, 300);
    assert!(has(&s, "thinking-motif"));
    let region = with_role(&mut s, "Status");
    assert_eq!(
        region.first().and_then(|h| h.label.as_deref()),
        Some("Thinking"),
        "the mark alone has a name"
    );
}

#[test]
fn thinking_indicator_timer_counts_seconds_hidden_from_the_reader_and_the_label_follows() {
    let rig = Rig::default();
    let mut s = rig.mount(ThinkingVariant::Timer);
    act(&mut s, || rig.active().set(true));
    step(&mut s, 300);
    assert!(shows(&s, "0s"));
    step(&mut s, 2_000);
    assert!(shows(&s, "2s"), "seconds since the work started, not since it showed");
    let timer_text_heard = heard(&mut s).iter().any(|h| {
        h.label
            .as_deref()
            .is_some_and(|l| l.ends_with('s') && l.starts_with('2'))
    });
    assert!(!timer_text_heard, "the reader is not told every second");
    act(&mut s, || rig.label().set("Searching the codebase".to_owned()));
    assert!(shows(&s, "Searching the codebase"));
}
