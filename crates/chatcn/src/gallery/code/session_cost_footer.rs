//! Session cost footer: a session at work, its tokens and cost ticking toward a $10 budget; then idle, near the
//! budget, paused at it, no budget with a long model name, loading and usage unavailable.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{SessionCostFooterProps, SessionCostLine, SessionStatus, session_cost_footer};
use crate::gallery::code::tick;
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

fn lines(cents: u64) -> Vec<SessionCostLine> {
    vec![
        SessionCostLine::new("Cached input", cents / 5)
            .tokens(Some(2_400_000))
            .detail(Some("90% cache hits".to_owned())),
        SessionCostLine::new("Input", cents / 4).tokens(Some(800_000)),
        SessionCostLine::new("Output", cents / 2).tokens(Some(96_000)),
        SessionCostLine::new(
            "Sandbox time",
            cents.saturating_sub((cents / 5).saturating_add(cents / 4).saturating_add(cents / 2)),
        ),
    ]
}

/// A footer under a framed surface, the way it sits under a session.
fn framed(footer: impl IntoElement) -> Element {
    let c = use_chatcn();
    div()
        .width(640.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().card)
        .child(div().height(40.0))
        .child(footer)
        .into_element()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let n = Signal::new(0_u64);
        tick(Duration::from_millis(900), move || {
            let k = n.get_untracked();
            if k >= 40 {
                return false;
            }
            n.set(k.saturating_add(1));
            true
        });
        let demo = session_cost_footer(move || {
            let k = n.get();
            let cents = 392_u64.saturating_add(k.saturating_mul(11));
            SessionCostFooterProps::new("Claude Sonnet 5.5", SessionStatus::Running)
                .input_tokens(3_200_000_u64.saturating_add(k.saturating_mul(41_000)))
                .output_tokens(96_000_u64.saturating_add(k.saturating_mul(1_300)))
                .cents(cents)
                .budget_cents(Some(1_000))
                .elapsed_ms(1_862_000)
                .breakdown(lines(cents))
        });
        let model = |s| SessionCostFooterProps::new("Claude Sonnet 5.5", s).budget_cents(Some(1_000));
        page_frame(
            "Session cost footer",
            "The status bar under a coding session: model, tokens, cost and time, with the budget on its top edge.",
            [
                example("Session cost footer", framed(demo)),
                example(
                    "Idle after a run",
                    framed(session_cost_footer(
                        model(SessionStatus::Idle)
                            .input_tokens(3_200_000)
                            .output_tokens(96_000)
                            .cents(392)
                            .elapsed_ms(1_862_000)
                            .breakdown(lines(392)),
                    )),
                ),
                example(
                    "Near the budget",
                    framed(session_cost_footer(
                        model(SessionStatus::Running)
                            .input_tokens(6_400_000)
                            .output_tokens(212_000)
                            .cents(861)
                            .elapsed_ms(3_310_000),
                    )),
                ),
                example(
                    "Paused at the budget",
                    framed(
                        session_cost_footer(
                            model(SessionStatus::Paused)
                                .input_tokens(7_500_000)
                                .output_tokens(251_000)
                                .cents(1_000)
                                .elapsed_ms(3_902_000),
                        )
                        .on_raise_budget(|| {}),
                    ),
                ),
                example(
                    "No budget, long model name",
                    framed(session_cost_footer(
                        SessionCostFooterProps::new(
                            "Claude Haiku 5.5, extended context, eu-central",
                            SessionStatus::Idle,
                        )
                        .input_tokens(812_000)
                        .output_tokens(19_000)
                        .cents(31)
                        .elapsed_ms(402_000),
                    )),
                ),
                example(
                    "Loading",
                    framed(session_cost_footer(
                        SessionCostFooterProps::new("", SessionStatus::Idle).loading(true),
                    )),
                ),
                example(
                    "Usage unavailable",
                    framed(session_cost_footer(
                        SessionCostFooterProps::new("", SessionStatus::Idle).error(Some(
                            "Usage is not reported for this provider. Add a billing key in Settings, Models."
                                .to_owned(),
                        )),
                    )),
                ),
            ],
        )
    })
    .into_element()
}

/// Let the session tick, then open the breakdown.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("working")?;
    s.wait(Duration::from_millis(2_000));
    s.settle()?;
    s.frame("ticked")?;
    Ok(())
}
