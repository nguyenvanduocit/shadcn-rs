//! Context window map gallery: a long support session at 82% with compaction quoted, drilled into tool schemas, a
//! fresh session, one over the window, and counting.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{ContextCategory, ContextItem, ContextWindowMapProps, context_window_map};
use crate::gallery::{click_named, example, page_frame};

fn session(history: u64) -> Vec<ContextCategory> {
    vec![
        ContextCategory::new("system", "System prompt").tokens(Some(3_100)),
        ContextCategory::new("tools", "Tool schemas")
            .description(Some("12 tools".into()))
            .items(vec![
                ContextItem::new("search", "search_orders", 4_200),
                ContextItem::new("refund", "issue_refund", 2_900),
                ContextItem::new("track", "track_parcel", 1_800),
                ContextItem::new("rest", "9 more tools", 5_300),
            ]),
        ContextCategory::new("history", "History")
            .description(Some("64 turns".into()))
            .items(vec![
                ContextItem::new("t31", "Tool result: order export", 28_000)
                    .detail(Some("search_orders, turn 31".into())),
                ContextItem::new("t12", "Tool result: tracking events", 9_400)
                    .detail(Some("track_parcel, turn 12".into())),
                ContextItem::new("rest", "62 other turns", history),
            ]),
        ContextCategory::new("files", "Files").items(vec![
            ContextItem::new("policy", "returns-policy.pdf", 21_000),
            ContextItem::new("faq", "faq.md", 6_800),
        ]),
    ]
}

/// The maps.
pub fn render() -> Element {
    page_frame(
        "Context window map",
        "What fills a model's context window, with drill in.",
        [
            example(
                "A long support session at 82%: open History to see which tool results fill it",
                context_window_map(
                    ContextWindowMapProps::new(200_000)
                        .model("Model large".into())
                        .categories(session(74_000))
                        .reserved_output(8_192)
                        .compact_at(Some(0.9))
                        .compact_saves(Some(52_000))
                        .on_compact(|| {}),
                ),
            ),
            example(
                "Drilled into tool schemas, a fresh session, over the window and counting",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(context_window_map(
                        ContextWindowMapProps::new(200_000)
                            .categories(session(64_000))
                            .reserved_output(8_192)
                            .default_open(Some("tools".into())),
                    ))
                    .child(context_window_map(
                        ContextWindowMapProps::new(200_000)
                            .categories(vec![
                                ContextCategory::new("system", "System prompt").tokens(Some(3_100)),
                                ContextCategory::new("tools", "Tool schemas").tokens(Some(14_200)),
                            ])
                            .reserved_output(8_192),
                    ))
                    .child(context_window_map(
                        ContextWindowMapProps::new(200_000)
                            .categories(session(110_000))
                            .reserved_output(8_192),
                    ))
                    .child(context_window_map(ContextWindowMapProps::new(200_000).loading(true))),
            ),
        ],
    )
    .into_element()
}

/// Open a category and go back.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "context-window-map-row")?;
    s.frame("rows")?;
    Ok(())
}
