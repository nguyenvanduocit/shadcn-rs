//! Gallery for gen cancel.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{GenCancelProps, GenCancelStatus, gen_cancel};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show a scripted response with the interaction.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("gen-cancel")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Gen cancel",
            "",
            [example(
                "Gen cancel",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let state = gui::Signal::new(GenCancelStatus::Generating);
                        let progress = gui::Signal::new(0.41);
                        column()
                            .child(gen_cancel(move || {
                                GenCancelProps::default()
                                    .status(state.get())
                                    .progress(progress.get())
                                    .prompt("Morning light in the hills".into())
                                    .on_cancel(move || state.set(GenCancelStatus::Cancelled))
                                    .on_retry(move || {
                                        progress.set(0.05);
                                        state.set(GenCancelStatus::Generating);
                                    })
                            }))
                            .child(button(
                                "gen-cancel-done",
                                || "Finish generation".into(),
                                move || state.set(GenCancelStatus::Done),
                            ))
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
    crate::gallery::click_named(s, "gen-cancel-action")?;
    s.wait(Duration::from_millis(190));
    s.frame("active")?;
    s.wait(Duration::from_millis(1370));
    s.frame("settled")?;
    crate::gallery::click_named(s, "gen-cancel-action")?;
    crate::gallery::click_named(s, "gen-cancel-done")?;
    s.frame("complete")?;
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
