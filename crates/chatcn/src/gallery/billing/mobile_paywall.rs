//! Mobile paywall gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{BillingStatus, MobilePaywallProps, PaywallPlan, mobile_paywall};
use crate::gallery::{example, page_frame};
use std::time::Duration;

fn checkout() -> Element {
    gui::once::component(|| {
        let status = gui::Signal::new(BillingStatus::Idle);
        mobile_paywall(
            MobilePaywallProps::default()
                .plans(vec![
                    PaywallPlan {
                        id: "annual".to_owned(),
                        label: "Annual".to_owned(),
                        price: "$120".to_owned(),
                        period: "per year".to_owned(),
                        trial_days: Some(7),
                        ..PaywallPlan::default()
                    },
                    PaywallPlan {
                        id: "monthly".to_owned(),
                        label: "Monthly".to_owned(),
                        price: "$20".to_owned(),
                        period: "per month".to_owned(),
                        ..PaywallPlan::default()
                    },
                ])
                .now(std::time::UNIX_EPOCH.checked_add(Duration::from_secs(1_800_000_000)))
                .status(status)
                .on_purchase(move |_| {
                    status.set(BillingStatus::Processing);
                    let _timer =
                        gui::clock::after(Duration::from_millis(350), move || status.set(BillingStatus::Success));
                })
                .on_done(|| {}),
        )
    })
    .into_element()
}

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Mobile paywall",
        "",
        [
            example("Mobile paywall", checkout()),
            example(
                "Payment failed",
                mobile_paywall(
                    MobilePaywallProps::default()
                        .plans(vec![PaywallPlan {
                            id: "monthly".to_owned(),
                            label: "Monthly".to_owned(),
                            price: "$20".to_owned(),
                            period: "per month".to_owned(),
                            ..PaywallPlan::default()
                        }])
                        .status(BillingStatus::Failed)
                        .error("Update your payment method and try again.".to_owned())
                        .on_purchase(|_| {}),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures the mounted state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "mobile-paywall-buy")?;
    s.frame("processing")?;
    s.wait(Duration::from_millis(450));
    s.settle()?;
    s.frame("confirmed")?;
    Ok(())
}
