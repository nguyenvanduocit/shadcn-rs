//! Phone keyboard gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            [
                example(
                    "Rewrite preview",
                    phone_keyboard(
                        PhoneKeyboardProps::default()
                            .mode(PhoneKeyboardMode::Rewrite)
                            .preview(Some("Could we move the meeting to Thursday?".into()))
                            .value(gui::Bind::default_value("move meeting thurs".into()))
                            .interactive(true),
                    ),
                ),
                example(
                    "Voice",
                    phone_keyboard(
                        PhoneKeyboardProps::default()
                            .mode(PhoneKeyboardMode::Voice)
                            .level(0.57)
                            .interactive(true),
                    ),
                ),
            ]
        };
        crate::gallery::page_frame("Phone keyboard", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "phone-keyboard-replace")?;
    s.frame("undo")?;
    Ok(())
}
