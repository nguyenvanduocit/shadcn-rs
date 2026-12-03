//! Search composer: a reader checking whether a filter jug is worth it (papers, past year), then each scope, a
//! narrowed recency, files without recency, a running search with Stop, a long query, a narrow field, disabled.

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, div, text};

use crate::composer::{PromptInputProps, SearchComposerProps, SendStatus, search_composer};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// One state with its caption above it.
fn state(caption: &'static str, width: f32, child: impl IntoElement) -> Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .width(width)
        .child(
            text(caption)
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || c.get().fg_subtle),
        )
        .child(child)
}

fn props() -> SearchComposerProps {
    SearchComposerProps::default()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let demo = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .width(672.0)
            .child(
                text("A reader asks whether their filter jug is worth it. Papers first, last year only.")
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted),
            )
            .child(
                search_composer(props())
                    .default_scope("academic")
                    .default_recency("year")
                    .default_value("do ceramic water filters remove microplastics"),
            )
            .child(
                text("Type @academic, or press Option 2, to search papers.")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(28.0)
            .child(state("Web, nothing typed", 672.0, search_composer(props())))
            .child(state(
                "Academic, a query typed",
                672.0,
                search_composer(props())
                    .default_scope("academic")
                    .default_value("sleep spindles and memory consolidation in older adults"),
            ))
            .child(state(
                "Social, narrowed to the past week",
                672.0,
                search_composer(props())
                    .default_scope("social")
                    .default_recency("week")
                    .default_value("what people say about the new night bus routes"),
            ))
            .child(state(
                "Files, which have no recency",
                672.0,
                search_composer(props()).default_scope("files").default_value("supplier contract renewal terms"),
            ))
            .child(state(
                "Searching, Stop in the send button",
                672.0,
                search_composer(props().input(PromptInputProps::default().status(SendStatus::Streaming)))
                    .default_recency("month")
                    .default_value("heat pump grants for terraced houses"),
            ))
            .child(state(
                "A long query wraps inside the field",
                672.0,
                search_composer(props()).default_scope("academic").default_recency("year").default_value(
                    "randomised trials comparing early mobilisation with bed rest after ankle fractures in adults \
                     over 65, with outcomes reported at 6 and 12 months",
                ),
            ))
            .child(state(
                "A narrow sidebar field",
                320.0,
                search_composer(props().hide_footnote(true)).default_scope("social").default_recency("day"),
            ))
            .child(state(
                "Disabled",
                672.0,
                search_composer(props().input(PromptInputProps::default().disabled(true))).default_scope("academic"),
            ));
        page_frame(
            "Search composer",
            "A search field with its scope inside it, switched from the keyboard, and recency for the scopes that have it.",
            [example("A reader's question", demo), example("States", states)],
        )
    })
    .into_element()
}

/// Switch to social with Alt 3, then open the recency menu.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "prompt-input-textarea")?;
    s.shortcut('3', gui::Modifiers::default().alt(true));
    s.settle()?;
    s.frame("social")?;
    crate::gallery::click_named(s, "search-composer-recency")?;
    s.frame("recency")?;
    Ok(())
}
