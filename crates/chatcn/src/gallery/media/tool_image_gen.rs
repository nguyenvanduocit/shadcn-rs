//! Image generation tool examples.
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

use crate::gallery::{example, page_frame};
use crate::media::{ToolImageGenProps, tool_image_gen};

/// Build the example and states.
pub fn render() -> Element {
    component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("generate_image")
                .stream_input(crate::Json::from(
                    serde_json::json!({"prompt":"A dusk ridge","size":"1536x1024","n":2}),
                ))
                .wait(Duration::from_millis(600))
                .output(serde_json::json!({"revised_prompt":"A violet ridge at dusk"}))
                .build(),
        );
        let source = crate::agents::ToolSource::new(move || {
            stream.with_messages(|m| {
                m.iter()
                    .flat_map(crate::ChatcnMessage::tools)
                    .next()
                    .map(crate::agents::ToolCallProps::from_part)
                    .unwrap_or_else(|| {
                        crate::agents::ToolCallProps::new("generate_image", crate::ToolDisplayState::InputStreaming)
                    })
            })
        });
        let images = super::variations();
        page_frame(
            "Image generation tool",
            "Read a tool call as it prepares, renders, and returns image variations.",
            [
                example(
                    "Live tool call",
                    tool_image_gen(
                        ToolImageGenProps::default()
                            .call(source)
                            .images(move || Some(images.clone())),
                    ),
                ),
                example(
                    "Provider refused",
                    tool_image_gen(
                        ToolImageGenProps::default()
                            .blocked(true)
                            .prompt(Some("A prompt the provider declined".to_owned())),
                    ),
                ),
            ],
        )
    })
    .into_element()
}

/// Exercise the preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(3000));
    s.frame("settled")?;
    Ok(())
}
