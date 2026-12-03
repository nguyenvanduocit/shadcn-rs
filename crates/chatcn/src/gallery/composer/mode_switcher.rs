//! Mode switcher: the tools menu in a composer; active modes show as chips that remove themselves and change the
//! placeholder.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::composer::{
    ModeChipsProps, ModeSwitcherProps, PromptInputProps, composer_modes, mode_chips, mode_placeholder, mode_switcher,
    prompt_input, prompt_input_submit,
};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let modes = Signal::new(vec!["research".to_owned()]);
        let composer = div().width(560.0).child(
            prompt_input(
                PromptInputProps::default()
                    .placeholder(move || mode_placeholder(&composer_modes(), &modes.get(), "Ask anything\u{2026}")),
            )
            .tools(move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .min_width(0.0)
                    .child(mode_switcher(ModeSwitcherProps::default()).model(modes))
                    .child(mode_chips(ModeChipsProps::default()).model(modes))
            })
            .actions(prompt_input_submit),
        );
        page_frame(
            "Mode switcher",
            "The tools menu: active modes become chips in the composer and change its placeholder.",
            [example("Tools menu", composer)],
        )
    })
    .into_element()
}

/// Deep research on, the menu open, web search on, then a chip turned off.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("research")?;
    crate::gallery::click_named(s, "mode-switcher-trigger")?;
    s.wait(std::time::Duration::from_millis(250));
    s.frame("menu")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());
    s.settle()?;
    s.wait(std::time::Duration::from_millis(250));
    s.frame("two-modes")?;
    crate::gallery::click_named(s, "mode-chip")?;
    s.wait(std::time::Duration::from_millis(250));
    s.frame("one-off")?;
    Ok(())
}
