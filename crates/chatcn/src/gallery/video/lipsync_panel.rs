//! Gallery for lipsync panel.
use crate::gallery::{example, page_frame};
use crate::video::{
    LipsyncFace, LipsyncIssue, LipsyncPanelProps, LipsyncResult, LipsyncStatus, LipsyncVoice, VideoSpan, lipsync_panel,
};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Lipsync Panel",
        "Review a voice and face pairing against the original at the same time.",
        [example(
            "Interactive preview",
            lipsync_panel(
                LipsyncPanelProps::default()
                    .face(Some(LipsyncFace::default().label("Original face".into()).duration(8.0)))
                    .voice(Some(
                        LipsyncVoice::default().label("Dubbed words".into()).duration(10.0),
                    ))
                    .status(LipsyncStatus::Ready)
                    .result(Some(LipsyncResult::default().score(0.52).issues(vec![
                            LipsyncIssue::default()
                                .id("late".into())
                                .label("Late consonants".into())
                                .span(VideoSpan { start: 2.0, end: 3.0 }),
                        ]))),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("review")?;
    Ok(())
}
