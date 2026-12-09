//! Team chat frame gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            let stream = sample_stream();
            [example(
                "Launch room",
                team_chat_frame(move || {
                    TeamChatFrameProps::default()
                        .channel(TeamFrameChannel {
                            id: "launch".into(),
                            name: "launch-room".into(),
                            members: 14,
                            ..TeamFrameChannel::default()
                        })
                        .messages(
                            stream
                                .messages()
                                .into_iter()
                                .map(|m| {
                                    let agent = m.role == crate::Role::Assistant;
                                    TeamFrameMessage {
                                        body: m.text(),
                                        id: m.id,
                                        author_id: if agent { "ledger" } else { "ari" }.into(),
                                        author: if agent { "Ledger" } else { "Ari" }.into(),
                                        initials: if agent { "L" } else { "A" }.into(),
                                        agent,
                                        ..TeamFrameMessage::default()
                                    }
                                })
                                .collect(),
                        )
                }),
            )]
        };
        crate::gallery::page_frame("Team chat frame", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_secs(2));
    s.frame("transcript")?;
    Ok(())
}
