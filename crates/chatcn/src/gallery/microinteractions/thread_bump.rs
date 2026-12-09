//! Gallery for thread bump.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{ThreadBumpProps, ThreadBumpThread, thread_bump};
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
                .tool_call("thread-bump")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Thread bump",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let threads = gui::Signal::new(vec![
                            ThreadBumpThread::new("plan", "Planning notes"),
                            ThreadBumpThread::new("review", "Review sheet"),
                        ]);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(10.0)
                            .child(thread_bump(move || ThreadBumpProps::default().threads(threads.get())))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("thread-bump-demo-0")
                                    .child("Receive a reply")
                                    .on_click(move |_| {
                                        (move || {
                                            threads.update(|rows| {
                                                if let Some(last) = rows.last_mut() {
                                                    last.unread = true;
                                                    last.time = Some("Just now".into());
                                                }
                                                rows.rotate_right(1);
                                            })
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

/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "thread-bump-demo-0")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
