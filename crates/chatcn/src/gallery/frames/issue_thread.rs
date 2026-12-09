//! Issue thread gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            [example(
                "Review ready",
                issue_thread(
                    IssueThreadProps::default()
                        .issue(IssueFrameIssue {
                            key: "ENG-42".into(),
                            title: "Retain timezone offsets".into(),
                            project: "Engineering".into(),
                            description: "Parsing should preserve the supplied offset.".into(),
                        })
                        .status(IssueFrameStatus::InReview)
                        .events(vec![IssueFrameEvent {
                            id: "pr".into(),
                            actor: IssueFrameActor {
                                name: "Pipit".into(),
                                initials: "P".into(),
                                agent: true,
                            },
                            kind: IssueFrameEventKind::PullRequest {
                                number: 125,
                                title: "Keep offsets".into(),
                                branch: "offsets".into(),
                                checks: vec![IssueFrameCheck {
                                    name: "Tests".into(),
                                    passed: Some(true),
                                }],
                            },
                            ..IssueFrameEvent::default()
                        }]),
                ),
            )]
        };
        crate::gallery::page_frame("Issue thread", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("review")?;
    Ok(())
}
