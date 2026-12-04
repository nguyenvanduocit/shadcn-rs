//! Generation stats: under a response, the popover, live while streaming, the dev panel, and the states.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, clock, div};

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::playground::{FinishReason, GenerationStatsProps, GenerationStatsVariant, generation_stats};

/// The reported figures of the demo answer.
fn reported() -> GenerationStatsProps {
    GenerationStatsProps::default()
        .model(Some("claude-sonnet-5-5".to_owned()))
        .ttft_ms(Some(412.0))
        .duration_ms(Some(2_520.0))
        .tokens_per_second(Some(86.4))
        .input_tokens(Some(4_812))
        .cached_input_tokens(Some(3_968))
        .output_tokens(Some(182))
        .reasoning_tokens(Some(1_240))
        .cost(Some(0.0172))
        .finish_reason(Some(FinishReason::Stop))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        // Live: the first token after 400 ms, then output grows until it stops.
        let live = Signal::new(
            reported()
                .live(true)
                .ttft_ms(None)
                .tokens_per_second(None)
                .output_tokens(None)
                .duration_ms(None)
                .cost(None)
                .finish_reason(None),
        );
        let _ = clock::after(Duration::from_millis(400), move || {
            live.update(|p| p.ttft_ms = Some(412.0))
        });
        for k in 1..=12_u64 {
            let _ = clock::after(
                Duration::from_millis(400_u64.saturating_add(k.saturating_mul(150))),
                move || {
                    live.update(|p| {
                        p.output_tokens = Some(k.saturating_mul(15));
                        p.tokens_per_second = Some(80.0 + f64::from(u32::try_from(k).unwrap_or(0)));
                    });
                },
            );
        }
        let _ = clock::after(Duration::from_millis(2_400), move || live.set(reported()));
        let states = stack(16.0)
            .child(labelled(
                "Cut off at the token limit",
                generation_stats(
                    reported()
                        .output_tokens(Some(4_096))
                        .finish_reason(Some(FinishReason::Length)),
                ),
            ))
            .child(labelled(
                "Stopped by the content filter",
                generation_stats(
                    reported()
                        .output_tokens(Some(38))
                        .finish_reason(Some(FinishReason::ContentFilter)),
                ),
            ))
            .child(labelled(
                "Provider error mid-stream",
                generation_stats(
                    GenerationStatsProps::default()
                        .model(Some("gpt-6.1-sol".to_owned()))
                        .ttft_ms(Some(1_380.0))
                        .output_tokens(Some(212))
                        .finish_reason(Some(FinishReason::Error)),
                ),
            ))
            .child(labelled(
                "Only some values reported",
                generation_stats(
                    GenerationStatsProps::default()
                        .model(Some("llama-4-maverick".to_owned()))
                        .output_tokens(Some(640))
                        .finish_reason(Some(FinishReason::Stop)),
                ),
            ))
            .child(labelled(
                "Nothing reported",
                generation_stats(GenerationStatsProps::default().variant(GenerationStatsVariant::Panel)),
            ))
            .child(labelled(
                "Waiting for the first token",
                generation_stats(
                    GenerationStatsProps::default()
                        .model(Some("claude-haiku-5-5".to_owned()))
                        .input_tokens(Some(1_184))
                        .live(true),
                ),
            ));
        page_frame(
            "Generation stats",
            "How a response was generated: model, time to first token, speed, tokens, cost and why it stopped. A \
             quiet line, an info popover, or a breakdown for dev panels.",
            [
                example(
                    "Under a response",
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .child(generation_stats(reported()))
                        .child(generation_stats(reported().variant(GenerationStatsVariant::Popover))),
                ),
                example(
                    "Breakdown popover",
                    generation_stats(reported().variant(GenerationStatsVariant::Popover)),
                ),
                example("Live while streaming", generation_stats(move || live.get())),
                example(
                    "Dev panel",
                    div()
                        .width(320.0)
                        .child(generation_stats(reported().variant(GenerationStatsVariant::Panel))),
                ),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Streaming, settled, the popover open.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.wait(Duration::from_millis(900));
    s.frame("streaming")?;
    s.wait(Duration::from_secs(2));
    s.frame("settled")?;
    crate::gallery::click_named(s, "generation-stats-trigger")?;
    s.wait(Duration::from_millis(300));
    s.frame("popover")?;
    Ok(())
}
