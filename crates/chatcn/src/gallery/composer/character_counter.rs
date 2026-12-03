//! Character counter: soft and hard limits as text and as a ring in a composer, and a token estimate.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::composer::{
    CharacterCounterProps, CounterMode, CounterVariant, PromptInputProps, character_counter, prompt_input,
    prompt_input_submit, use_prompt_input,
};
use crate::gallery::{example, page_frame};

/// A composer whose actions hold a counter `tune` sets up over its text.
fn composer(start: &str, tune: fn(CharacterCounterProps) -> CharacterCounterProps) -> gui::Div {
    div().width(520.0).child(
        prompt_input(PromptInputProps::default())
            .default_value(start)
            .actions(move || {
                let h = use_prompt_input();
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(character_counter(tune(
                        CharacterCounterProps::default()
                            .value(move || h.as_ref().map(|h| h.text()).unwrap_or_default()),
                    )))
                    .child(prompt_input_submit())
            }),
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let limits = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(composer("Short and sweet.", |p| p.limit(280)))
            .child(composer(&"Near the limit. ".repeat(16), |p| p.limit(280)))
            .child(composer(&"Over the limit now. ".repeat(16), |p| {
                p.limit(280).variant(CounterVariant::Ring)
            }));
        let tokens = composer("Summarize the attached contract in three bullets.", |p| {
            p.limit(100).mode(CounterMode::Tokens)
        });
        page_frame(
            "Character counter",
            "A character or token budget with soft and hard limits, as text or a ring, announced only at thresholds.",
            [example("Character limit", limits), example("Token estimate", tokens)],
        )
    })
    .into_element()
}

/// The three states, then typing in the first.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("states")?;
    crate::gallery::click_named(s, "prompt-input-textarea")?;
    s.type_text(" More words.");
    s.settle()?;
    s.frame("typed")?;
    Ok(())
}
