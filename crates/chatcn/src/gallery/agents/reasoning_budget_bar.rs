//! Reasoning budget bar: a question thought through on High effort, the ring and the bar filling as tokens arrive;
//! then early, spent, done, bare and marked bars, rings, and the picker, disabled too.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text, text_bound};

use crate::agents::{
    ReasoningBudgetProps, ReasoningBudgetStatus, ReasoningEffortChoice, ReasoningEffortPickerProps, format_count,
    reasoning_budget_bar, reasoning_budget_ring, reasoning_effort_picker,
};
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

fn budget_of(effort: &str) -> u64 {
    ReasoningEffortChoice::defaults()
        .into_iter()
        .find(|e| e.value == effort)
        .map_or(8_192, |e| e.budget)
}

fn live() -> gui::Div {
    let c = use_chatcn();
    let effort = Signal::new("high".to_owned());
    let used = Signal::new(0_u64);
    for k in 1..=30_u64 {
        let _ = gui::clock::after(Duration::from_millis(k.saturating_mul(300)), move || {
            used.set(k.saturating_mul(5_243) / 30);
        });
    }
    let done = move || used.get() >= 5_243;
    let props = move || {
        let e = effort.get();
        ReasoningBudgetProps::new(used.get(), budget_of(&e))
            .status(if done() {
                ReasoningBudgetStatus::Done
            } else {
                ReasoningBudgetStatus::Streaming
            })
            .effort(Some(
                ReasoningEffortChoice::defaults()
                    .into_iter()
                    .find(|x| x.value == e)
                    .map_or_else(String::new, |x| x.label),
            ))
            .marks(vec![1_024, 4_096])
    };
    div()
        .width(512.0)
        .padding(20.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().card)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
        .child(
            div().display(Display::Flex).justify_content(Justify::End).child(
                div()
                    .padding_x(12.0)
                    .padding_y(8.0)
                    .radius(move || c.get().radius.lg)
                    .background(move || c.get().fill)
                    .text_size(13.0)
                    .child(text("Can a customer still get a card refund after seven months?")),
            ),
        )
        .child(reasoning_effort_picker(ReasoningEffortPickerProps::default()).model(effort))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(12.0)
                .child(reasoning_budget_ring(move || props().size(44)))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .child(
                            text_bound(move || if done() { "Thought for 9 s" } else { "Thinking" }.to_owned())
                                .font_weight(500)
                                .text_size(13.0),
                        )
                        .child(
                            text_bound(move || format!("{} reasoning tokens", format_count(used.get())))
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle),
                        ),
                ),
        )
        .child(reasoning_budget_bar(props))
}

fn states() -> gui::Div {
    let bar = |p: ReasoningBudgetProps| div().width(360.0).child(reasoning_budget_bar(p));
    let pair = |a: gui::Div, b: gui::Div| div().display(Display::Flex).gap(40.0).child(a).child(b);
    let ring = |used: u64, budget: u64, status: ReasoningBudgetStatus, size: u16| {
        reasoning_budget_ring(ReasoningBudgetProps::new(used, budget).status(status).size(size))
    };
    stack(760.0, 24.0)
        .child(pair(
            bar(ReasoningBudgetProps::new(240, 1_024).effort(Some("Low".to_owned()))),
            bar(ReasoningBudgetProps::new(8_192, 8_192).effort(Some("High".to_owned()))),
        ))
        .child(pair(
            bar(ReasoningBudgetProps::new(5_312, 8_000)
                .effort(Some("High".to_owned()))
                .status(ReasoningBudgetStatus::Done)),
            div()
                .width(360.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(text("Thought for 14 s").font_weight(500).text_size(13.0))
                .child(reasoning_budget_bar(
                    ReasoningBudgetProps::new(3_100, 8_000)
                        .bare(true)
                        .status(ReasoningBudgetStatus::Done),
                )),
        ))
        .child(reasoning_budget_bar(
            ReasoningBudgetProps::new(10_400, 32_768)
                .effort(Some("Max".to_owned()))
                .marks(vec![1_024, 4_096, 8_192]),
        ))
        .child(pair(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(20.0)
                .child(ring(3_400, 8_192, ReasoningBudgetStatus::Streaming, 56))
                .child(ring(1_024, 1_024, ReasoningBudgetStatus::Streaming, 56))
                .child(ring(5_300, 8_192, ReasoningBudgetStatus::Done, 56))
                .child(ring(21_500, 32_768, ReasoningBudgetStatus::Streaming, 72)),
            stack(364.0, 12.0)
                .child(reasoning_effort_picker(ReasoningEffortPickerProps::default()).default_value("medium"))
                .child(
                    reasoning_effort_picker(ReasoningEffortPickerProps::default().disabled(true)).default_value("high"),
                ),
        ))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Reasoning budget bar",
            "Reasoning tokens against the effort budget as a bar or a ring, with an effort picker that sets the \
             budget.",
            [example("Reasoning budget bar", live()), example("States", states())],
        )
    })
    .into_element()
}

/// Thinking, then done.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(Duration::from_secs(3));
    s.frame("thinking")?;
    s.wait(Duration::from_secs(7));
    s.frame("done")?;
    Ok(())
}
