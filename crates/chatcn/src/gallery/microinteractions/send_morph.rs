//! Gallery for send morph.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{SendMorphProps, send_morph};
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
                .tool_call("send-morph")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Send morph",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let draft = gui::Signal::new("Share the delivery timeline.".to_owned());
                        let sent = gui::Signal::new(String::new());
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(12.0)
                            .child(shadcn::input().model(draft).named("send-morph-demo-input"))
                            .child(send_morph(move || {
                                SendMorphProps::default()
                                    .text(sent.get())
                                    .from(Some(gui::Bounds {
                                        x: 0.0,
                                        y: -46.0,
                                        width: 300.0,
                                        height: 30.0,
                                    }))
                                    .to(Some(gui::Bounds {
                                        x: 0.0,
                                        y: 0.0,
                                        width: 300.0,
                                        height: 40.0,
                                    }))
                            }))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("send-morph-demo-action")
                                    .child("Send")
                                    .on_click(move |_| {
                                        (move || {
                                            let text = draft.get_untracked();
                                            if !text.trim().is_empty() {
                                                sent.set(text);
                                                draft.set(String::new());
                                            }
                                        })()
                                    }),
                            )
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
    crate::gallery::click_named(s, "send-morph-demo-action")?;
    s.wait(Duration::from_millis(140));
    s.frame("in motion")?;
    s.wait(Duration::from_millis(710));
    s.frame("settled")?;
    Ok(())
}
