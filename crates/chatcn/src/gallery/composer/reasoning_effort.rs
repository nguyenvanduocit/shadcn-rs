//! Reasoning effort: the segmented Low, Medium, High control with its sliding indicator (32 and 28 px), the Think
//! toggles, and both in a composer's toolbar.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text_bound};

use crate::composer::{
    PromptInputProps, ReasoningEffortProps, ReasoningEffortSize, ThinkToggleProps, prompt_input, prompt_input_submit,
    reasoning_effort, think_toggle,
};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let effort = Signal::new("medium".to_owned());
        let said = move || {
            match effort.get().as_str() {
                "low" => "Answers right away. Best for quick lookups.",
                "high" => "Thinks longest before answering, for hard problems.",
                _ => "Thinks before answering. The default for most tasks.",
            }
            .to_owned()
        };
        let segmented = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .align_items(Align::Center)
            .gap(16.0)
            .child(reasoning_effort(ReasoningEffortProps::default().icon(true)).model(effort))
            .child(
                text_bound(said)
                    .named("reasoning-effort-said")
                    .text_size(13.0)
                    .text_color(move || c.get().fg_subtle),
            )
            .child(
                reasoning_effort(ReasoningEffortProps::default().size(ReasoningEffortSize::Sm)).default_value("high"),
            );
        let toggles = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(12.0)
            .child(think_toggle(ThinkToggleProps::default()).default_value(true))
            .child(think_toggle(
                ThinkToggleProps::default().label("Think longer".to_owned()),
            ))
            .child(think_toggle(ThinkToggleProps::default().disabled(true)));
        let composer = div().width(520.0).child(
            prompt_input(PromptInputProps::default())
                .tools(|| {
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .child(think_toggle(ThinkToggleProps::default()))
                        .child(reasoning_effort(
                            ReasoningEffortProps::default().size(ReasoningEffortSize::Sm),
                        ))
                })
                .actions(prompt_input_submit),
        );
        page_frame(
            "Reasoning effort",
            "How hard the model thinks: a segmented Low, Medium, High control, or a compact Think toggle.",
            [
                example("Segmented", segmented),
                example("Think toggle", toggles),
                example("In a composer", composer),
            ],
        )
    })
    .into_element()
}

/// Medium, then High by the pointer (the indicator slides), then Low by the keys (it snaps).
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("medium")?;
    let (x, y) = crate::gallery::center_of(s, "reasoning-effort-group")?;
    s.click(x + 50.0, y);
    s.settle()?;
    s.wait(std::time::Duration::from_millis(150));
    s.frame("sliding")?;
    s.wait(std::time::Duration::from_millis(300));
    s.press(gui::NamedKey::Home, gui::Modifiers::default());
    s.settle()?;
    s.frame("low")?;
    crate::gallery::click_named(s, "think-toggle")?;
    s.frame("think")?;
    Ok(())
}
