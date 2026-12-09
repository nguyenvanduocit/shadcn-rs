//! Gallery for attach bloom.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{AttachBloomItem, AttachBloomProps, AttachBloomSide, attach_bloom};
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
                .tool_call("attach-bloom")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Attach bloom",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(12.0)
                            .child(attach_bloom(
                                AttachBloomProps::default().side(AttachBloomSide::Bottom).items(vec![
                                    AttachBloomItem::new("upload", "Upload a file")
                                        .icon(Some(gui::Icon::Upload))
                                        .hint(Some("Up to 10".into())),
                                    AttachBloomItem::new("camera", "Add a picture").icon(Some(gui::Icon::Image)),
                                    AttachBloomItem::new("scan", "Scan a page").disabled(true),
                                ]),
                            ))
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
    crate::gallery::click_named(s, "attach-bloom-trigger")?;
    s.wait(Duration::from_millis(850));
    s.frame("settled")?;
    Ok(())
}
