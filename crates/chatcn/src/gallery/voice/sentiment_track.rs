//! Sentiment track preview.
use crate::gallery::{example, page_frame};
use crate::voice::{SentimentEvent, SentimentPoint, SentimentTrackProps, sentiment_track};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Sentiment track",
            "",
            [example(
                "Preview",
                sentiment_track(
                    SentimentTrackProps::default()
                        .points(vec![
                            SentimentPoint { t: 0.0, value: 0.2 },
                            SentimentPoint { t: 8.0, value: -0.8 },
                            SentimentPoint { t: 24.0, value: 0.7 },
                        ])
                        .events(vec![SentimentEvent {
                            t: 8.0,
                            label: "Duplicate charge".into(),
                        }])
                        .time(12.0)
                        .on_seek(|_| {}),
                ),
            )],
        )
    })
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    Ok(())
}
