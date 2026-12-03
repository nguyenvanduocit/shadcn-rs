//! Pinned message: a meetup thread with three pins that the strip walks in turn, and every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, div};

use super::stack;
use crate::conversation::{PinnedItem, pinned_mark, pinned_message, use_pinned_marks};
use crate::gallery::{example, page_frame};

/// The thread: id, author, text.
const THREAD: [(&str, &str, &str); 5] = [
    (
        "m1",
        "Bao Tran",
        "Speakers so far: Bao, Saoirse and Kofi. Fifteen minutes each with five for questions.",
    ),
    (
        "m2",
        "Kofi Mensah",
        "Slides go in the shared folder by Wednesday 18:00 so the AV team can test them on the venue projector.",
    ),
    (
        "m3",
        "Jonas Weber",
        "Head count form: 64 yes, 9 maybe. Two vegan, one nut allergy.",
    ),
    (
        "m4",
        "Saoirse Byrne",
        "Can someone check whether the venue has a lectern? I would rather not hold a laptop.",
    ),
    (
        "m5",
        "Rita Carvalho",
        "They have one, plus two handheld mics. I asked for a clicker too.",
    ),
];

fn pin(i: usize) -> PinnedItem {
    let (id, who, text) = THREAD.get(i).copied().unwrap_or_default();
    PinnedItem::new(id, text).author(who)
}

fn pins(n: usize) -> Vec<PinnedItem> {
    let extra = [
        PinnedItem::new("x1", "Doors at 18:30, talks from 19:00.").author("Rita Carvalho"),
        PinnedItem::new("x2", "Parking is at the Mercado garage, validated at the door.").author("Saoirse Byrne"),
        PinnedItem::new("x3", "Bring a badge from the last meetup if you still have one.").author("Bao Tran"),
    ];
    [pin(2), pin(1), pin(0)].into_iter().chain(extra).take(n).collect()
}

/// A label over its example.
fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(12.0)
        .width(560.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let marks = use_pinned_marks();
        let list = Signal::new(pins(3));
        let thread = THREAD.iter().fold(stack(16.0).padding(16.0), |col, (id, who, text)| {
            col.child(pinned_mark(
                marks,
                *id,
                stack(4.0)
                    .padding(8.0)
                    .child(div().text_size(12.0).font_weight(500).child(*who))
                    .child(div().text_size(14.0).child(*text)),
            ))
        });
        let demo = div()
            .width(560.0)
            .border(1.0)
            .radius(12.0)
            .overflow(Overflow::Hidden)
            .child(
                pinned_message(move || list.get())
                    .marks(marks)
                    .on_unpin(move |id| list.update(|l| l.retain(|p| p.id != id))),
            )
            .child(thread);
        let states = stack(32.0)
            .child(labelled("One pin", pinned_message(pins(1)).on_unpin(|_| {})))
            .child(labelled(
                "Three pins, on the second",
                pinned_message(pins(3)).default_index(1).on_unpin(|_| {}),
            ))
            .child(labelled(
                "Six pins, the rail follows",
                pinned_message(pins(6)).default_index(4).on_unpin(|_| {}),
            ))
            .child(labelled(
                "A long pin, read only",
                pinned_message(vec![
                    PinnedItem::new(
                        "long",
                        "Reminder for everyone presenting: keep your slides to sixteen by nine, send a PDF fallback, \
                         and test your clicker with the venue projector before the doors open.",
                    )
                    .author("Kofi Mensah"),
                ]),
            ))
            .child(labelled("Disabled", pinned_message(pins(3)).disabled(true)));
        page_frame(
            "Pinned message",
            "The strip at the top of a thread that holds its pins: press it to jump to a pin and step to the next.",
            [example("Meetup thread", demo), example("States", states)],
        )
    })
    .into_element()
}

/// The strip pressed twice: two pins marked in turn.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "pinned-message-jump")?;
    s.wait(Duration::from_millis(300));
    s.frame("jumped")?;
    crate::gallery::click_named(s, "pinned-message-jump")?;
    s.wait(Duration::from_millis(2_000));
    s.frame("second")?;
    Ok(())
}
