//! Gallery for tool toggle.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{ToolToggleGlyph, ToolToggleProps, tool_toggle};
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
                .tool_call("tool-toggle")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Tool toggle",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(12.0)
                                .child(tool_toggle(ToolToggleProps::default().label("Search the web".into())))
                        },
                    ),
                ),
                example(
                    "Image enabled",
                    tool_toggle(
                        ToolToggleProps::default()
                            .glyph(ToolToggleGlyph::Image)
                            .label("Image".into())
                            .default_pressed(true),
                    ),
                ),
                example(
                    "Code disabled by default",
                    tool_toggle(
                        ToolToggleProps::default()
                            .glyph(ToolToggleGlyph::Code)
                            .label("Code".into()),
                    ),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Record the initial and settled interaction.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "tool-toggle")?;
    s.wait(Duration::from_millis(850));
    s.frame("settled")?;
    Ok(())
}
