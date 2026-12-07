//! A payment plan with each step rated, and the badge, meter and gate in their states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, div, text};

use super::{grid, labelled};
use crate::gallery::{click_named, example, page_frame};
use crate::safety::{
    RiskBadgeProps, RiskBadgeVariant, RiskFactor, RiskGateProps, RiskGateStatus, RiskLevel, RiskMeterProps, RiskSize,
    risk_badge, risk_gate, risk_meter,
};

fn badges(size: RiskSize) -> Div {
    div()
        .display(Display::Flex)
        .gap(8.0)
        .child(risk_badge(RiskBadgeProps::new(RiskLevel::Low).size(size)))
        .child(risk_badge(RiskBadgeProps::new(RiskLevel::Medium).size(size)))
        .child(risk_badge(RiskBadgeProps::new(RiskLevel::High).size(size)))
}

use gui::Div;

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Risk badge",
            "Low, medium and high risk for agent actions, each with its own shape.",
            [
                example(
                    "A payment plan",
                    div()
                        .max_width(Length::Px(560.0))
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .child(
                            text("Pay Tallis Freight 4,860.00 EUR by bank transfer ").child(risk_badge(
                                RiskBadgeProps::new(RiskLevel::High)
                                    .size(RiskSize::Sm)
                                    .reason(Some("Moves money and cannot be pulled back.".to_owned()))
                                    .factors(vec!["Spends money".into(), "Cannot be undone".into()]),
                            )),
                        )
                        .child(risk_gate(
                            RiskGateProps::new(RiskLevel::Low, "Read the last 30 days of invoices in Drive")
                                .reason(Some("Reads files you already shared. Nothing changes.".to_owned()))
                                .factors(vec!["Read only".into(), "Stays in your workspace".into()])
                                .score(Some(0.15)),
                        )),
                ),
                example(
                    "States",
                    grid()
                        .child(labelled("Small", badges(RiskSize::Sm)))
                        .child(labelled("Large", badges(RiskSize::Lg)))
                        .child(labelled(
                            "Glyph only",
                            div()
                                .display(Display::Flex)
                                .gap(8.0)
                                .child(risk_badge(
                                    RiskBadgeProps::new(RiskLevel::Low).variant(RiskBadgeVariant::Glyph),
                                ))
                                .child(risk_badge(
                                    RiskBadgeProps::new(RiskLevel::High).variant(RiskBadgeVariant::Glyph),
                                )),
                        ))
                        .child(labelled(
                            "Meter",
                            risk_meter(RiskMeterProps::new(RiskLevel::Medium).factors(vec![
                                RiskFactor::new("Writes 12 records", Some(2)),
                                "Undo for 30 days".into(),
                            ])),
                        ))
                        .child(labelled(
                            "Gate, one click below high",
                            risk_gate(
                                RiskGateProps::new(RiskLevel::Medium, "Archive 214 newsletters")
                                    .factors(vec!["Changes 214 threads".into()]),
                            ),
                        ))
                        .child(labelled(
                            "Gate, high risk holds",
                            risk_gate(RiskGateProps::new(RiskLevel::High, "Delete the staging database")),
                        ))
                        .child(labelled(
                            "Gate, denied",
                            risk_gate(
                                RiskGateProps::new(RiskLevel::High, "Delete the staging database")
                                    .status(Some(RiskGateStatus::Denied)),
                            ),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Approve the low risk step.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "risk-gate-approve")?;
    s.frame("approved")?;
    Ok(())
}
