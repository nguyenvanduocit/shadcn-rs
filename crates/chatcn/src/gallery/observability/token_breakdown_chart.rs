//! Token breakdown chart: ten days of tokens by kind as caching rolls out, and one chat's context window; then
//! share, rows per request, loading and empty.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::observability::{labelled, wobble};
use crate::gallery::{click_named, example, page_frame};
use crate::observability::{TokenBreakdownChartProps, TokenLayout, TokenUsage, TokenVariant, token_breakdown_chart};

/// Ten days of usage, caching rising.
pub(crate) fn days() -> Vec<TokenUsage> {
    (0..10_u32)
        .map(|d| {
            let w = wobble(5, d);
            let cached = 60_000.0 + f64::from(d) * 32_000.0;
            let input = 520_000.0 - cached * 0.4 + w * 60_000.0;
            TokenUsage::new(
                format!("Oct {}", d.saturating_add(15)),
                to_count(input),
                to_count(cached + w * 20_000.0),
                to_count(110_000.0 + w * 30_000.0),
                to_count(20_000.0 + f64::from(d) * 6_000.0),
            )
        })
        .collect()
}

use crate::gallery::observability::count as to_count;

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let context = TokenBreakdownChartProps::new(vec![TokenUsage::new("chat", 22_000, 96_000, 4_000, 12_000)])
            .variant(TokenVariant::Context)
            .context_window(Some(200_000))
            .title("Context window, this chat".to_owned());
        let requests = (0..5_u32)
            .map(|i| {
                TokenUsage::new(
                    format!("req_7c41e2a9_{i:02}"),
                    4_000_u64.saturating_add(u64::from(i).saturating_mul(900)),
                    12_000,
                    800_u64.saturating_add(u64::from(i).saturating_mul(120)),
                    u64::from(i).saturating_mul(400),
                )
            })
            .collect();
        page_frame(
            "Token breakdown chart",
            "Input, cached, output and reasoning tokens per day or request, or one context window.",
            [
                example(
                    "Ten days as caching rolls out, and one chat's window",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .width(760.0)
                        .child(token_breakdown_chart(
                            TokenBreakdownChartProps::new(days()).title("Tokens by kind, support agent".to_owned()),
                        ))
                        .child(token_breakdown_chart(context)),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .width(760.0)
                        .child(labelled(
                            "Share",
                            token_breakdown_chart(
                                TokenBreakdownChartProps::new(days())
                                    .variant(TokenVariant::Share)
                                    .height(160.0),
                            ),
                        ))
                        .child(labelled(
                            "Rows per request",
                            token_breakdown_chart(
                                TokenBreakdownChartProps::new(requests)
                                    .layout(TokenLayout::Horizontal)
                                    .headline(false)
                                    .title("Tokens per request".to_owned()),
                            ),
                        ))
                        .child(labelled(
                            "Loading",
                            token_breakdown_chart(TokenBreakdownChartProps::default().loading(true).height(120.0)),
                        ))
                        .child(labelled(
                            "Empty",
                            token_breakdown_chart(TokenBreakdownChartProps::default()),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Light a kind, then show the table.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "token-breakdown-pill")?;
    s.frame("input lit")?;
    click_named(s, "token-breakdown-table-toggle")?;
    s.frame("the table")?;
    Ok(())
}
