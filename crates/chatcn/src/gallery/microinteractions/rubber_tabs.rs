//! Gallery for rubber tabs.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{RubberTabsItem, RubberTabsProps, rubber_tabs};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Samples from a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("rubber-tabs")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Rubber tabs",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(12.0)
                            .child(rubber_tabs(RubberTabsProps::default().tabs(vec![
                                RubberTabsItem::new("summary", "Summary", gui::text("Run overview")),
                                RubberTabsItem::new("trace", "Trace", gui::text("Execution trace")),
                            ])))
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Record the start and final state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());

    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
