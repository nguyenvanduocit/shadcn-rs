//! Agent lanes: three attempts at one fix, compared and one used; then two models answering one question, with
//! Compare on and the best value of each row marked.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError, Signal, div, icon, text};

use crate::gallery::{click_named, example, page_frame};
use crate::runs::{AgentLane, AgentLanesProps, Better, LaneMetric, LaneStatus as S, agent_lanes};
use crate::theme::use_chatcn;

/// The three attempts.
#[must_use]
pub fn attempts() -> Vec<AgentLane> {
    vec![
        AgentLane::new("a", "Attempt A", S::Done)
            .monogram(Some("A".to_owned()))
            .description(Some("Wait on the confirmation heading".to_owned()))
            .step(Some("20 of 20 runs passed".to_owned()))
            .duration(Some(Duration::from_secs(112)))
            .output(Some(
                "The test waits a fixed 2 s for the order to save, and the preview database sometimes takes \
                 longer.\n\nI replaced the sleep with an assertion on the heading, which retries until it \
                 appears:\n\n```ts\nawait expect(\n  page.getByRole(\"heading\", { name: \"Order confirmed\" }),\n\
                 ).toBeVisible({ timeout: 10_000 })\n```\n\nPassed 20 of 20 runs."
                    .to_owned(),
            ))
            .metrics(vec![
                LaneMetric::new("Diff", "+3 \u{2212}1"),
                LaneMetric::new("Runs", "20 of 20"),
            ]),
        AgentLane::new("b", "Attempt B", S::Done)
            .monogram(Some("B".to_owned()))
            .description(Some("Mock the payment API".to_owned()))
            .step(Some("20 of 20 runs passed".to_owned()))
            .duration(Some(Duration::from_secs(160)))
            .output(Some(
                "The slow part is the call to the payment sandbox. I mocked it with page.route so the test stops \
                 depending on the network:\n\n```ts\nawait page.route(\"**/api/payments\", (route) =>\n  \
                 route.fulfill({ json: { status: \"succeeded\" } }),\n)\n```\n\nPassed 20 of 20 runs, but it no \
                 longer covers the real payment call."
                    .to_owned(),
            ))
            .metrics(vec![
                LaneMetric::new("Diff", "+14 \u{2212}0"),
                LaneMetric::new("Runs", "20 of 20"),
            ]),
        AgentLane::new("c", "Attempt C", S::Failed)
            .monogram(Some("C".to_owned()))
            .description(Some("Retry the whole test".to_owned()))
            .step(Some("18 of 20 runs passed".to_owned()))
            .duration(Some(Duration::from_secs(185)))
            .output(Some(
                "Setting retries: 3 in playwright.config.ts for the checkout project hides the flake in most \
                 runs.\n\n```ts\n{ name: \"checkout\", retries: 3 }\n```"
                    .to_owned(),
            ))
            .error(Some(
                "Failed 2 of 20 runs even with retries. The race is still there, so retrying is not a fix.".to_owned(),
            ))
            .metrics(vec![
                LaneMetric::new("Diff", "+1 \u{2212}0"),
                LaneMetric::new("Runs", "18 of 20"),
            ]),
    ]
}

fn models() -> Vec<AgentLane> {
    let metrics = |secs: f64, time: &str, sources: f64, cost: f64| {
        vec![
            LaneMetric::new("Duration", time).score(Some(secs)),
            LaneMetric::new("Sources", format!("{sources}"))
                .score(Some(sources))
                .better(Better::Higher),
            LaneMetric::new("Cost", format!("${cost:.2}")).score(Some(cost)),
        ]
    };
    vec![
        AgentLane::new("fast", "Fast model", S::Done)
            .description(Some("Low reasoning effort".to_owned()))
            .step(Some("Summary written".to_owned()))
            .duration(Some(Duration::from_secs(14)))
            .metrics(metrics(14.0, "14 s", 6.0, 0.02))
            .output(Some(
                "Postgres with pgvector is enough below about 5M vectors. Above that, a dedicated store like \
                 turbopuffer is cheaper per GB and keeps p95 under 50 ms."
                    .to_owned(),
            )),
        AgentLane::new("deep", "Deep model", S::Done)
            .description(Some("High reasoning effort".to_owned()))
            .step(Some("Report written".to_owned()))
            .duration(Some(Duration::from_secs(96)))
            .metrics(metrics(96.0, "1 m 36 s", 23.0, 0.41))
            .output(Some(
                "For the 12M embeddings in the runs table, pgvector with HNSW reaches 0.95 recall at 38 ms p95 on a \
                 64 GB instance, but index builds take 41 minutes and block writes. turbopuffer stores the same set \
                 for about a quarter of the monthly cost, with cold queries near 400 ms. Recommendation: keep \
                 pgvector for the hot 30 days, archive older vectors to turbopuffer."
                    .to_owned(),
            )),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let winner: Signal<Option<String>> = Signal::new(None);
        let fix = agent_lanes(move || {
            AgentLanesProps::new(attempts())
                .title(Some("Fix the flaky checkout test".to_owned()))
                .winner_id(winner.get())
                .lane_height(416.0)
        })
        .on_pick(move |id| winner.set(Some(id)))
        .on_undo_pick(move || winner.set(None))
        .on_retry(|_| {});
        let note = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .padding_x(4.0)
            .text_size(13.0)
            .text_color(move || c.get().fg_muted)
            .child(text("Compare the attempts, then use one.").flex_grow(1.0))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .icon_size(14.0)
                    .text_color(move || c.get().fg)
                    .child(icon(Icon::RotateCcw))
                    .child(text("Run again")),
            );
        let compare = agent_lanes(
            AgentLanesProps::new(models())
                .title(Some("Which vector database for 12M embeddings?".to_owned()))
                .lane_height(352.0),
        )
        .default_compare(true)
        .on_pick(|_| {});
        page_frame(
            "Agent lanes",
            "Parallel agents side by side: status, step and streaming output; compare them and use one.",
            [
                example(
                    "Parallel attempts",
                    div()
                        .width(832.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .child(fix)
                        .child(note),
                ),
                example("Compare", div().width(768.0).child(compare)),
            ],
        )
    })
    .into_element()
}

/// Compare, then use the first attempt.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("lanes")?;
    click_named(s, "agent-lanes-compare")?;
    s.frame("compare")?;
    click_named(s, "agent-lane-use")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("picked")?;
    Ok(())
}
