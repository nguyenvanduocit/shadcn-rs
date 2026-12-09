//! Gallery for rewind.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{RewindMessage, RewindProps, rewind};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Show the response in its native states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("rewind")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Rewind",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let target = gui::Signal::new(None::<String>);
                        let messages = gui::Signal::new(vec![
                            RewindMessage::new("draft", "User", "A fresh draft").checkpoint(Some("Draft".into())),
                            RewindMessage::new("pass", "Assistant", "A first pass"),
                            RewindMessage::new("notes", "User", "A later note"),
                        ]);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(10.0)
                            .child(rewind(move || {
                                RewindProps::default()
                                    .messages(messages.get())
                                    .rewind_to(target.get())
                                    .on_restore(move |id| target.set(Some(id)))
                                    .on_rewound(move |id| {
                                        messages.update(|m| {
                                            if let Some(i) = m.iter().position(|v| v.id == id) {
                                                m.truncate(i + 1);
                                            }
                                        })
                                    })
                            }))
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "rewind-restore")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
