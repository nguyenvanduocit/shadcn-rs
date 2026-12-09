//! Keyboard gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            let typing = use_type_along(
                "Summarize the incident".into(),
                11.0,
                Duration::from_millis(300),
                FrameScriptOptions::default(),
                || false,
            );
            [
                example(
                    "Typing",
                    col(8.0)
                        .child(text_bound(move || typing.with(|s| s.typed.clone())))
                        .child(keyboard(move || {
                            KeyboardProps::default().pressed(typing.with(|s| s.pressed.clone()))
                        })),
                ),
                example(
                    "Shortcut",
                    keyboard(
                        KeyboardProps::default()
                            .highlight(vec!["MetaLeft".into(), "KeyK".into()])
                            .fn_row(KeyboardFunctionRow::Half),
                    ),
                ),
            ]
        };
        crate::gallery::page_frame("Keyboard", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_secs(3));
    s.frame("typed")?;
    Ok(())
}
