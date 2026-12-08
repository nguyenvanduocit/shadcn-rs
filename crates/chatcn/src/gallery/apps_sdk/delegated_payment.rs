//! Delegated payment gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Delegated payment",
            "Review a grant and inspect its active charges.",
            [
                example(
                    "Interactive widget",
                    delegated_payment(
                        DelegatedPaymentProps::default()
                            .agent("Pantry assistant".to_owned())
                            .merchants(vec![DelegatedMerchant {
                                id: "shop".to_owned(),
                                label: "Studio shop".to_owned(),
                                ..Default::default()
                            }])
                            .expiries(vec![DelegatedExpiry {
                                id: "week".to_owned(),
                                label: "One week".to_owned(),
                                until: i64::MAX,
                            }])
                            .grant(gui::Bind::default_value(DelegatedGrant {
                                limit: 5000,
                                merchants: vec!["shop".to_owned()],
                                expiry: "week".to_owned(),
                            }))
                            .on_approve(|_| {}),
                    ),
                ),
                example(
                    "Alternate state",
                    delegated_payment(
                        DelegatedPaymentProps::default()
                            .status(DelegatedStatus::Active)
                            .token_id("demo-secret-99ab".to_owned())
                            .grant(gui::Bind::default_value(DelegatedGrant {
                                limit: 5000,
                                ..Default::default()
                            }))
                            .charges(vec![DelegatedCharge {
                                id: "one".to_owned(),
                                merchant: "Studio shop".to_owned(),
                                amount: 4200,
                                at: 0,
                                label: "Coffee order".to_owned(),
                            }])
                            .on_revoke(|()| {}),
                    ),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "delegated-allow")?;
    s.frame("changed")?;

    Ok(())
}
