//! Touch playback gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            [example(
                "Touching a setting",
                div()
                    .height(180.0)
                    .position(Position::Relative)
                    .child(sample_screen())
                    .child(touch_playback(TouchPlaybackProps::default().x(0.62).y(0.43).action(
                        TouchPlaybackAction {
                            id: Some("tap".into()),
                            kind: TouchPlaybackKind::LongPress,
                            label: "Open settings".into(),
                            hold: Some(Duration::from_millis(550)),
                        },
                    ))),
            )]
        };
        crate::gallery::page_frame("Touch playback", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(120));
    s.frame("contact")?;
    s.wait(Duration::from_secs(2));
    s.frame("idle")?;
    Ok(())
}
