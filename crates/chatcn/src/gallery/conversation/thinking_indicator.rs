//! Thinking indicator: the three variants, a custom verb, and the timing rule (a fast reply shows nothing, a slow
//! one holds for 400 ms).

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::conversation::{ThinkingIndicatorProps, ThinkingVariant, thinking_indicator};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let variants = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(thinking_indicator(
                ThinkingIndicatorProps::default().delay(Duration::ZERO),
            ))
            .child(thinking_indicator(
                ThinkingIndicatorProps::default()
                    .variant(ThinkingVariant::Timer)
                    .delay(Duration::ZERO),
            ))
            .child(thinking_indicator(
                ThinkingIndicatorProps::default()
                    .variant(ThinkingVariant::Motif)
                    .delay(Duration::ZERO),
            ))
            .child(thinking_indicator(
                ThinkingIndicatorProps::default()
                    .label("Searching the codebase".to_owned())
                    .delay(Duration::ZERO),
            ));
        let active = Signal::labeled("thinking demo active", false);
        let reply = |ms: u64| {
            move |_: &gui::ClickEvent| {
                active.set(true);
                // The reply's first token: the work ends after `ms`.
                let _ = gui::clock::after(Duration::from_millis(ms), move || active.set(false));
            }
        };
        let timing = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(
                div()
                    .display(Display::Flex)
                    .gap(8.0)
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("thinking-fast")
                            .child("200 ms reply")
                            .on_click(reply(200)),
                    )
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("thinking-slow")
                            .child("350 ms reply")
                            .on_click(reply(350)),
                    ),
            )
            .child(thinking_indicator(
                ThinkingIndicatorProps::default().active(move || active.get()),
            ));
        page_frame(
            "Thinking indicator",
            "Nothing for 300 ms, then a shimmering label that stays at least 400 ms, so it never flashes.",
            [example("Variants", variants), example("Never flashes", timing)],
        )
    })
    .into_element()
}

/// The variants, then a fast reply (nothing shows) and a slow one (shown at 300 ms, held to 700 ms).
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("variants")?;
    crate::gallery::click_named(s, "thinking-fast")?;
    s.wait(Duration::from_millis(250));
    s.frame("fast reply, nothing shown")?;
    s.wait(Duration::from_millis(500));
    crate::gallery::click_named(s, "thinking-slow")?;
    s.wait(Duration::from_millis(320));
    s.frame("slow reply, shown at 300 ms")?;
    s.wait(Duration::from_millis(200));
    s.frame("held past the reply")?;
    s.wait(Duration::from_millis(300));
    s.frame("gone after 400 ms")?;
    Ok(())
}
