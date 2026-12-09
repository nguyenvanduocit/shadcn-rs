//! Meeting grid gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            [example(
                "Design review",
                meeting_grid(
                    MeetingGridProps::default()
                        .title("Design review".into())
                        .elapsed("12:04".into())
                        .people(vec![
                            MeetingPerson {
                                id: "one".into(),
                                name: "Ari".into(),
                                initials: "AR".into(),
                                viewer: true,
                                ..MeetingPerson::default()
                            },
                            MeetingPerson {
                                id: "two".into(),
                                name: "Jules".into(),
                                initials: "JU".into(),
                                tone: 2,
                                ..MeetingPerson::default()
                            },
                        ])
                        .assistant(Some(MeetingAssistant {
                            name: "Notes".into(),
                            level: 0.4,
                            state: "Listening".into(),
                        }))
                        .captions(vec![MeetingCaption {
                            id: "live".into(),
                            speaker: "Jules".into(),
                            text: "Let's ship the compact view.".into(),
                            live: true,
                        }])
                        .notes(vec![MeetingNote {
                            id: "decision".into(),
                            text: "Ship the compact view".into(),
                            at: "12:03".into(),
                            ..MeetingNote::default()
                        }]),
                ),
            )]
        };
        crate::gallery::page_frame("Meeting grid", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "meeting-grid-toggle-captions")?;
    s.frame("captions-off")?;
    Ok(())
}
