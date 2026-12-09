//! Gallery for suggestion fly.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{SuggestionFlyProps, suggestion_fly};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Build the live example and alternate states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("suggestion-fly")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Suggestion fly",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let revision = gui::Signal::new(0_u64);
                        let draft = gui::Signal::new(String::new());
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(12.0)
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("suggestion-fly-demo-action")
                                    .child("Draft an agenda")
                                    .on_click(move |_| (move || revision.update(|n| *n = n.wrapping_add(1)))()),
                            )
                            .child(suggestion_fly(move || {
                                SuggestionFlyProps::default()
                                    .revision(revision.get())
                                    .text("Draft an agenda".into())
                                    .prompt("Draft a meeting agenda for Monday.".into())
                                    .from(Some(gui::Bounds {
                                        x: 0.0,
                                        y: -50.0,
                                        width: 160.0,
                                        height: 24.0,
                                    }))
                                    .to(Some(gui::Bounds {
                                        x: 0.0,
                                        y: 8.0,
                                        width: 280.0,
                                        height: 28.0,
                                    }))
                                    .on_land(move |text| draft.set(text))
                            }))
                            .child(shadcn::input().model(draft).named("suggestion-fly-demo-input"))
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Record the initial and settled interaction.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "suggestion-fly-demo-action")?;
    s.wait(Duration::from_millis(140));
    s.frame("in motion")?;
    s.wait(Duration::from_millis(710));
    s.frame("settled")?;
    Ok(())
}
