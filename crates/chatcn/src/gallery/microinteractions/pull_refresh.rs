//! Gallery for pull refresh.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{MicrointeractionContent, PullRefreshProps, pull_refresh};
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
                .tool_call("pull-refresh")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Pull refresh",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let updated = gui::Signal::new(false);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(12.0)
                            .child(pull_refresh(
                                PullRefreshProps::default()
                                    .content(Some(MicrointeractionContent::new(gui::text_bound(move || {
                                        if updated.get() {
                                            "Refreshed item".into()
                                        } else {
                                            "Earlier item".into()
                                        }
                                    }))))
                                    .on_refresh(move |reply| {
                                        updated.set(true);
                                        reply.done(None);
                                    }),
                            ))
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
    crate::gallery::click_named(s, "pull-refresh-button")?;
    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
