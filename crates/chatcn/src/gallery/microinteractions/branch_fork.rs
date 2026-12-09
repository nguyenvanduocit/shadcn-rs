//! Gallery for branch fork.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{BranchForkMessage, BranchForkProps, branch_fork};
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
                .tool_call("branch-fork")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Branch fork",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let fork = gui::Signal::new(None::<String>);
                        let composer = MicrointeractionContent::new(
                            shadcn::input().placeholder("Write in this branch".to_owned()),
                        );
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(12.0)
                            .child(branch_fork(move || {
                                BranchForkProps::default()
                                    .messages(vec![
                                        BranchForkMessage::new("first", "User", "Sketch the schedule"),
                                        BranchForkMessage::new("second", "Assistant", "Tuesday and Thursday are open"),
                                    ])
                                    .fork_at(fork.get())
                                    .on_fork(move |id| fork.set(id))
                                    .children(Some(composer.clone()))
                            }))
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
    crate::gallery::click_named(s, "branch-fork-branch")?;
    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
