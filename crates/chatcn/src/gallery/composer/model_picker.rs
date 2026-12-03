//! Model picker: in a composer's toolbar, grouped by provider with search, capability glyphs, a New tag and a locked
//! model; then the trigger's states (default, small, loading, disabled).

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};

use crate::composer::{
    ModelCapability as Cap, ModelOption, ModelPickerProps, ModelPickerSize, ModelProvider, PromptInputProps,
    model_picker, prompt_input, prompt_input_submit,
};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The demo's models and providers.
#[must_use]
pub fn models() -> ModelPickerProps {
    ModelPickerProps::new(
        vec![
            ModelOption::new("claude-sonnet-5-5", "Claude Sonnet 5.5", "anthropic")
                .description(Some("Fast and strong at code".to_owned()))
                .capabilities(vec![Cap::Vision, Cap::Tools, Cap::Reasoning]),
            ModelOption::new("claude-opus-5-5", "Claude Opus 5.5", "anthropic")
                .description(Some("Deepest reasoning".to_owned()))
                .capabilities(vec![Cap::Vision, Cap::Tools, Cap::Reasoning])
                .is_new(true),
            ModelOption::new("claude-haiku-5", "Claude Haiku 5", "anthropic")
                .description(Some("Quick everyday answers".to_owned()))
                .capabilities(vec![Cap::Tools]),
            ModelOption::new("gpt-6-1-sol", "GPT-6.1 Sol", "openai")
                .description(Some("General purpose".to_owned()))
                .capabilities(vec![Cap::Vision, Cap::Tools]),
            ModelOption::new("gpt-6-1-pro", "GPT-6.1 Pro", "openai")
                .capabilities(vec![Cap::Vision, Cap::Tools, Cap::Reasoning])
                .disabled(true)
                .disabled_reason(Some("Needs the Team plan".to_owned())),
            ModelOption::new("gemini-3-8-flash", "Gemini 3.8 Flash", "google")
                .description(Some("Long context, low cost".to_owned()))
                .capabilities(vec![Cap::Vision]),
        ],
        vec![
            ModelProvider::new("anthropic", "Anthropic"),
            ModelProvider::new("openai", "OpenAI"),
            ModelProvider::new("google", "Google"),
        ],
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let composer = div().width(520.0).child(
            prompt_input(PromptInputProps::default())
                .tools(|| model_picker(models().size(ModelPickerSize::Sm)).default_value("claude-sonnet-5-5"))
                .actions(prompt_input_submit),
        );
        let row = |label: &'static str, picker: Element| {
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Between)
                .gap(24.0)
                .width(320.0)
                .child(text(label).text_size(13.0).text_color(move || c.get().fg_subtle))
                .child(picker)
        };
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(row(
                "Default",
                model_picker(models()).default_value("gpt-6-1-sol").into_element(),
            ))
            .child(row(
                "Small",
                model_picker(models().size(ModelPickerSize::Sm))
                    .default_value("gemini-3-8-flash")
                    .into_element(),
            ))
            .child(row("Loading", model_picker(models().loading(true)).into_element()))
            .child(row(
                "Disabled",
                model_picker(models().disabled(true))
                    .default_value("gpt-6-1-sol")
                    .into_element(),
            ));
        page_frame(
            "Model picker",
            "Model menu for the composer, grouped by provider, with search, capability glyphs and a New tag.",
            [example("In a composer", composer), example("States", states)],
        )
    })
    .into_element()
}

/// Closed, open, filtered by a capability, then a pick.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("closed")?;
    crate::gallery::click_named(s, "model-picker-trigger")?;
    s.frame("open")?;
    s.type_text("reasoning");
    s.settle()?;
    s.frame("filtered")?;
    s.press(gui::NamedKey::ArrowDown, gui::Modifiers::default());
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.frame("picked")?;
    Ok(())
}
