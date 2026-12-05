//! Sankey chart: a week of support chats from channel to intent to outcome, then shares with flow always on,
//! model spend coloured by source and by target, loading, empty and a failed load.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::data::{
    ChartHeadline, DataTone, DataValueFormat, SankeyChartProps, SankeyFlow, SankeyLink, SankeyLinkColor, SankeyNode,
    SankeyNodeValue, sankey_chart,
};
use crate::gallery::{example, page_frame};

/// The support week: channel, intent, outcome.
#[must_use]
pub fn support_week() -> SankeyChartProps {
    let n = SankeyNode::new;
    let l = SankeyLink::new;
    SankeyChartProps::default()
        .title("Where support chats went this week")
        .description("By channel, what people asked, and how it ended")
        .headline(Some(ChartHeadline::new("71%", "answered by AI")))
        .columns(vec!["Channel".into(), "Intent".into(), "Outcome".into()])
        .unit("chats")
        .nodes(vec![
            n("web", "Web"),
            n("ios", "iOS"),
            n("slack", "Slack"),
            n("how", "How to"),
            n("bug", "Bug report"),
            n("billing", "Billing"),
            n("ai", "Answered by AI").tone(Some(DataTone::Good)),
            n("person", "Handed to a person").tone(Some(DataTone::Neutral)),
            n("left", "Left unanswered").tone(Some(DataTone::Bad)),
        ])
        .links(vec![
            l("web", "how", 4_120.0),
            l("web", "bug", 1_380.0),
            l("web", "billing", 960.0),
            l("ios", "how", 2_210.0),
            l("ios", "bug", 1_150.0),
            l("ios", "billing", 540.0),
            l("slack", "how", 1_310.0),
            l("slack", "bug", 610.0),
            l("slack", "billing", 200.0),
            l("how", "ai", 6_920.0),
            l("how", "person", 410.0),
            l("how", "left", 310.0),
            l("bug", "ai", 1_240.0),
            l("bug", "person", 1_710.0),
            l("bug", "left", 190.0),
            l("billing", "ai", 720.0),
            l("billing", "person", 940.0),
            l("billing", "left", 40.0),
        ])
}

/// Model spend by team.
fn spend() -> SankeyChartProps {
    let n = SankeyNode::new;
    let l = SankeyLink::new;
    SankeyChartProps::default()
        .title("Model spend, March")
        .columns(vec!["Team".into(), "Model".into()])
        .value_format(DataValueFormat::Currency("USD".into()))
        .height(200.0)
        .nodes(vec![
            n("eng", "Engineering"),
            n("support", "Support"),
            n("opus", "Claude Opus 5.5"),
            n("sonnet", "Claude Sonnet 5.5"),
            n("haiku", "Claude Haiku 5.5"),
        ])
        .links(vec![
            l("eng", "opus", 2_140.0),
            l("eng", "sonnet", 860.0),
            l("support", "sonnet", 1_220.0),
            l("support", "haiku", 410.0),
        ])
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Sankey chart",
            "Where things flow, step by step. Point at a step to light every flow through it.",
            [
                example("Support chats this week", sankey_chart(support_week())),
                example(
                    "States",
                    stack(16.0)
                        .child(sankey_chart(
                            support_week()
                                .flow(SankeyFlow::Always)
                                .node_value(SankeyNodeValue::Share)
                                .description("Flow always on, shares instead of amounts"),
                        ))
                        .child(sankey_chart(spend().link_color(SankeyLinkColor::Source)))
                        .child(sankey_chart(
                            spend()
                                .link_color(SankeyLinkColor::Target)
                                .node_value(SankeyNodeValue::None),
                        ))
                        .child(sankey_chart(spend().loading(true)))
                        .child(sankey_chart(SankeyChartProps::default().title("Nothing flowed yet")))
                        .child(sankey_chart(
                            spend().error(Some("The flows did not load.".into())).on_retry(|| {}),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Point at a step, then show the table.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    let (x, y) = crate::gallery::center_of(s, "sankey-chart-plot")?;
    s.hover(x, y);
    s.settle()?;
    s.frame("pointed")?;
    crate::gallery::click_named(s, "sankey-chart-table-toggle")?;
    s.frame("table")?;
    Ok(())
}
