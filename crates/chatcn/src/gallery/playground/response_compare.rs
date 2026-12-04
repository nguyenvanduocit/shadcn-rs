//! Response compare: a blind A/B test, two answers streaming at once, four models, and the states.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, clock};

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::playground::{CompareResponse, CompareStatus, ResponseCompareVote, response_compare};

const PROMPT: &str =
    "Write a Postgres query that returns each customer's most recent order, including customers with no orders.";

const A: &str = "Use `DISTINCT ON` with a `LEFT JOIN`, so customers without orders still get a row:\n\n```sql\nselect distinct on (c.id)\n  c.id,\n  c.email,\n  o.id as order_id,\n  o.created_at\nfrom customers c\nleft join orders o on o.customer_id = c.id\norder by c.id, o.created_at desc nulls last;\n```\n\n`DISTINCT ON (c.id)` keeps the first row per customer, and the `order by` makes that the newest order.\n\nFor large tables, add an index on `orders (customer_id, created_at desc)`.";

const B: &str = "A lateral join reads well and uses an index on `orders (customer_id, created_at)` directly:\n\n```sql\nselect c.id, c.email, last.id as order_id, last.created_at\nfrom customers c\nleft join lateral (\n  select o.id, o.created_at\n  from orders o\n  where o.customer_id = c.id\n  order by o.created_at desc\n  limit 1\n) last on true;\n```\n\nThe `left join ... on true` keeps customers with no orders, with nulls in the order columns.";

fn a() -> CompareResponse {
    CompareResponse::new("a", "claude-sonnet-5-5", A)
        .ttft_ms(Some(520.0))
        .duration_ms(Some(4_310.0))
        .tokens_per_second(Some(56.0))
        .output_tokens(Some(214))
}

fn b() -> CompareResponse {
    CompareResponse::new("b", "gpt-6.1-sol", B)
        .ttft_ms(Some(1_240.0))
        .duration_ms(Some(5_980.0))
        .tokens_per_second(Some(50.0))
        .output_tokens(Some(236))
}

/// The first `n` characters of `s`.
fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let live = Signal::new(vec![
            a().text(String::new()).status(CompareStatus::Pending).output_tokens(None).duration_ms(None),
            b().text(String::new()).status(CompareStatus::Pending).output_tokens(None).duration_ms(None),
        ]);
        for k in 1..=20_usize {
            let ms = 300_u64.saturating_add(u64::try_from(k).unwrap_or(0).saturating_mul(120));
            let _ = clock::after(Duration::from_millis(ms), move || {
                live.update(|v| {
                    for (r, full) in v.iter_mut().zip([A, B]) {
                        let n = full.chars().count().saturating_mul(k) / 20;
                        r.text = cut(full, n);
                        r.status = if k == 20 { CompareStatus::Done } else { CompareStatus::Streaming };
                        r.output_tokens = Some(u64::try_from(k).unwrap_or(0).saturating_mul(11));
                    }
                });
            });
        }
        let four = vec![
            a(),
            b(),
            CompareResponse::new("c", "gemini-3-pro", "Use a window function: `row_number() over (partition by customer_id order by created_at desc)` and keep row 1, joined from customers with a `left join`.")
                .ttft_ms(Some(880.0))
                .output_tokens(Some(120)),
            CompareResponse::new("d", "llama-4-maverick", "Group orders by customer and take `max(created_at)`, then join back to orders.")
                .ttft_ms(Some(340.0))
                .output_tokens(Some(64)),
        ];
        let states = stack(16.0)
            .child(labelled(
                "One response failed, one still waiting",
                response_compare(vec![
                    CompareResponse::new("a", "gpt-6.1-sol", "")
                        .status(CompareStatus::Error)
                        .error_text(Some(
                            "The provider closed the stream after 30 s (504 Gateway Timeout). Retry this response, \
                             or lower max output tokens."
                                .to_owned(),
                        )),
                    CompareResponse::new("b", "claude-sonnet-5-5", "").status(CompareStatus::Pending),
                ])
                .prompt(PROMPT)
                .body_height(160.0)
                .on_retry(|_| {}),
            ))
            .child(labelled(
                "Blind result after a tie vote",
                response_compare(vec![a(), b()])
                    .prompt(PROMPT)
                    .blind(true)
                    .body_height(160.0)
                    .default_vote(Some(ResponseCompareVote::Tie)),
            ))
            .child(labelled(
                "Stacked tabs at a narrow width",
                gui::div()
                    .width(420.0)
                    .child(response_compare(vec![a(), b()]).prompt(PROMPT).body_height(160.0)),
            ));
        page_frame(
            "Response compare",
            "Two to four model responses to the same prompt, side by side: parallel streaming, blind voting, synced \
             scrolling, and tabs on narrow screens.",
            [
                example(
                    "Blind A/B test",
                    response_compare(vec![a(), b()]).prompt(PROMPT).blind(true).body_height(240.0),
                ),
                example(
                    "Streaming in parallel",
                    response_compare(move || live.get()).prompt(PROMPT).body_height(240.0),
                ),
                example(
                    "Four models",
                    response_compare(four)
                        .body_height(200.0)
                        .default_vote(Some(ResponseCompareVote::Winner("a".to_owned()))),
                ),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Streaming, finished, a vote that reveals the names.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.wait(Duration::from_millis(1_200));
    s.frame("streaming")?;
    s.wait(Duration::from_secs(3));
    s.frame("finished")?;
    crate::gallery::click_named(s, "response-compare-vote")?;
    s.wait(Duration::from_millis(300));
    s.frame("revealed")?;
    Ok(())
}
