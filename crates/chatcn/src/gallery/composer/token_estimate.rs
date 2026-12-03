//! Token estimate: under a composer, then its states (nothing typed, a short question, near the limit, over it, no
//! price, attached files).

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text};

use crate::composer::{
    PromptInputProps, TokenEstimateProps, TokenModel, prompt_input, prompt_input_submit, token_estimate,
};
use crate::gallery::{example, page_frame};
use crate::planning::ContextSegment;
use crate::theme::use_chatcn;

/// The demo's model.
#[must_use]
pub fn opus() -> TokenModel {
    TokenModel::new("Claude Opus 5.5", 128_000).input_price(Some(5.0))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let draft = Signal::new(String::new());
        let live = div()
            .width(560.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(
                prompt_input(PromptInputProps::default())
                    .model(draft)
                    .actions(prompt_input_submit),
            )
            .child(
                div().padding_x(12.0).child(token_estimate(
                    TokenEstimateProps::default()
                        .text(move || draft.get())
                        .model(opus())
                        .context(vec![ContextSegment::new("Conversation", 71_940)])
                        .reserve(8_000),
                )),
            );
        let state = |title: &'static str, props: TokenEstimateProps| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .child(text(title).text_size(12.0).text_color(move || c.get().fg_faint))
                .child(token_estimate(props))
        };
        let base = || {
            TokenEstimateProps::default()
                .model(opus())
                .context(vec![ContextSegment::new("Conversation", 92_900)])
        };
        let states = div()
            .width(560.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(state("Nothing typed", base()))
            .child(state(
                "A short question",
                base().text("What is the notice period for termination?"),
            ))
            .child(state("Near the limit", base().attached(17_800)))
            .child(state("Over the limit", base().attached(37_300)))
            .child(state(
                "A local model with no price",
                TokenEstimateProps::default()
                    .model(TokenModel::new("Local 8B, quantized", 8_192))
                    .context(vec![ContextSegment::new("Conversation", 3_180)])
                    .text("Summarize the call notes."),
            ))
            .child(state(
                "Attached files",
                TokenEstimateProps::default()
                    .model(opus())
                    .context(vec![ContextSegment::new("Conversation", 2_400)])
                    .attached(23_400)
                    .text("Compare these."),
            ));
        page_frame(
            "Token estimate",
            "A live token and cost estimate under the composer that never jitters and warns near the limit.",
            [example("Live", live), example("States", states)],
        )
    })
    .into_element()
}

/// Typing a question, the count gliding, then settled.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("empty")?;
    crate::gallery::click_named(s, "prompt-input-textarea")?;
    s.type_text("What does clause 14.2 say about renewal notice, and does it override the master agreement?");
    s.settle()?;
    s.wait(std::time::Duration::from_millis(80));
    s.frame("gliding")?;
    s.wait(std::time::Duration::from_millis(200));
    s.frame("settled")?;
    Ok(())
}
