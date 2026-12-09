//! Gallery for merge line.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{MergeLineCommit, MergeLineProps, merge_line};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("merge-line")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Merge line",
            "",
            [example(
                "Merge line",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let merged = gui::Signal::new(false);
                        merge_line(move || {
                            MergeLineProps::default()
                                .branch("agent/fix-refresh".into())
                                .branch_commits(vec![
                                    MergeLineCommit::new("a", "Add a cold-start test"),
                                    MergeLineCommit::new("b", "Read the token after the write"),
                                ])
                                .main_commits(vec![MergeLineCommit::new("c", "Bump the SDK to 4.2")])
                                .merged(merged.get())
                                .on_merge(move || merged.set(true))
                        })
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "merge-line-merge")?;
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
