//! Gallery for auto title.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{AutoTitleProps, auto_title};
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
                .tool_call("auto-title")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Auto title",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let title = gui::Signal::new(String::new());
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(12.0)
                                .child(auto_title(move || AutoTitleProps::default().title(title.get())))
                                .child(
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                        .named("auto-title-demo-action")
                                        .child("Generate title")
                                        .on_click(move |_| (move || title.set("Plan the next release".into()))()),
                                )
                        },
                    ),
                ),
                example(
                    "Already titled",
                    auto_title(AutoTitleProps::default().title("Investigate slow requests".into())),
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
    crate::gallery::click_named(s, "auto-title-demo-action")?;
    s.wait(Duration::from_millis(980));
    s.frame("settled")?;
    Ok(())
}
