//! Gallery for temporary-chat.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{
    TemporaryChatBannerProps, TemporaryChatProps, TemporaryChatToggleVariant, temporary_chat, temporary_chat_banner,
};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    gui::component::once::component(|| {
        let temporary = gui::Signal::new(false);
        gui::div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .child(temporary_chat(move || {
                TemporaryChatProps::default()
                    .variant(TemporaryChatToggleVariant::Label)
                    .pressed(Some(temporary.get()))
                    .on_pressed_change(move |on| temporary.set(on))
            }))
            .child(gui::component::show(
                move || temporary.get(),
                move || {
                    temporary_chat_banner(TemporaryChatBannerProps::default().on_turn_off(move || temporary.set(false)))
                },
            ))
    })
    .into_element()
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Temporary chat", "", [example("Temporary mode", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "temporary-chat-toggle")?;
    s.frame("enabled")?;
    click_named(s, "temporary-chat-off")?;
    s.frame("disabled")?;
    Ok(())
}
