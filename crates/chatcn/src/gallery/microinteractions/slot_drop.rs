//! Gallery for slot drop.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{SlotDropEvent, SlotDropProps, SlotDropTone, slot_drop};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("slot-drop")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Slot drop",
            "",
            [example(
                "Slot drop",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let active = gui::Signal::new(false);
                        column()
                            .child(button(
                                "slot-drop-demo",
                                || "Book design review".into(),
                                move || active.update(|value| *value = !*value),
                            ))
                            .child(slot_drop(move || {
                                let booked = active.get();
                                let mut events = vec![
                                    SlotDropEvent::new("stand", "Standup", 0, 30),
                                    SlotDropEvent::new("focus", "Focus time", if booked { 105 } else { 60 }, 60),
                                    SlotDropEvent::new("lunch", "Lunch", 180, 60),
                                ];
                                if booked {
                                    events.push(SlotDropEvent {
                                        tone: SlotDropTone::Accent,
                                        ..SlotDropEvent::new("review", "Design review", 60, 45)
                                    });
                                }
                                SlotDropProps::default()
                                    .events(events)
                                    .arriving(booked.then(|| "review".into()))
                            }))
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the interaction at rest and after it has settled.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "slot-drop-demo")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;

    Ok(())
}
fn column() -> gui::Div {
    use gui::prelude::*;
    gui::div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
}

fn button(name: &'static str, label: impl Fn() -> String + 'static, action: impl Fn() + 'static) -> gui::Div {
    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
        .named(name)
        .child(gui::text_bound(label))
        .on_click(move |_| action())
        .into_div()
}
