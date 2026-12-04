//! Quick replies: a single choice with Other, multi select chips and a list with a limit, and every state.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};

use crate::gallery::{click_named, example, page_frame};
use crate::generative_ui::{
    QuickRepliesLayout, QuickRepliesMode, QuickRepliesProps, QuickReplyAnswer, QuickReplyOption as O, quick_replies,
};

fn captioned(caption: &'static str, body: Element) -> gui::Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(text(caption).text_size(12.0).opacity(0.6))
        .child(body)
}

fn merge() -> Vec<O> {
    vec![
        O::new("merge", "Yes, merge it"),
        O::new("wait", "Wait for review"),
        O::new("close", "Close the pull request"),
    ]
}

/// The page.
#[must_use]
pub fn render() -> Element {
    let flaky = QuickRepliesProps::new(
        "How should I handle the flaky test?",
        vec![
            O::new("fix", "Find the root cause"),
            O::new("retry", "Add a retry for now"),
            O::new("skip", "Skip it in CI"),
            O::new("own", "Assign it to its owner"),
        ],
    )
    .allow_other(true);
    let checks = QuickRepliesProps::new(
        "Which checks should run before every deploy?",
        ["Type check", "Unit tests", "End-to-end tests", "Lint", "Bundle size"]
            .iter()
            .map(|l| O::new(l.to_lowercase(), *l))
            .collect(),
    )
    .mode(QuickRepliesMode::Multi)
    .allow_other(true);
    let regions = QuickRepliesProps::new(
        "Pick up to two regions for the read replicas.",
        vec![
            O::new("fra", "Frankfurt").description(Some("eu-central-1, 18 ms from most of your users".to_owned())),
            O::new("iad", "Virginia").description(Some("us-east-1, cheapest egress".to_owned())),
            O::new("sin", "Singapore").description(Some("ap-southeast-1, 3 % of traffic today".to_owned())),
            O::new("gru", "S\u{e3}o Paulo")
                .description(Some("Not available on your plan".to_owned()))
                .disabled(true),
        ],
    )
    .mode(QuickRepliesMode::Multi)
    .layout(QuickRepliesLayout::List)
    .max(Some(2));
    page_frame(
        "Quick replies",
        "Choices the model offers inline: a pick sends, or several picks and Send, then the replies lock.",
        [
            example("Single choice", quick_replies(flaky)),
            example(
                "Multiple choice",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(quick_replies(checks))
                    .child(quick_replies(regions)),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(captioned(
                        "Streaming options",
                        quick_replies(QuickRepliesProps::new("Merge?", Vec::new()).loading(true)),
                    ))
                    .child(captioned(
                        "Answered",
                        quick_replies(QuickRepliesProps::new("Merge?", merge()).answer(Some(QuickReplyAnswer {
                            values: vec!["wait".to_owned()],
                            other: None,
                        }))),
                    ))
                    .child(captioned(
                        "Answered with Other",
                        quick_replies(QuickRepliesProps::new("Merge?", merge()).answer(Some(QuickReplyAnswer {
                            values: vec!["merge".to_owned()],
                            other: Some("Squash the commits first".to_owned()),
                        }))),
                    ))
                    .child(captioned(
                        "Disabled while the agent runs",
                        quick_replies(QuickRepliesProps::new("Merge?", merge()).disabled(true)),
                    ))
                    .child(captioned(
                        "No shortcuts, long labels",
                        quick_replies(
                            QuickRepliesProps::new(
                                "When?",
                                vec![
                                    O::new("batch", "Rewrite the migration so it runs in batches of 10,000 rows"),
                                    O::new("tonight", "Run it tonight during the maintenance window"),
                                ],
                            )
                            .shortcuts(false),
                        ),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Picks the first answer, which locks the replies.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "quick-replies-option")?;
    s.frame("answered")?;
    Ok(())
}
