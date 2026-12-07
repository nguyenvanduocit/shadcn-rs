//! Spend approval: an agent asks past its limit with a countdown, and the states.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{SpendApprovalProps, SpendItem, SpendStatus, spend_approval};
use crate::gallery::content::picture;
use crate::gallery::{click_named, example, page_frame};

/// The daypack request.
#[must_use]
pub fn request() -> SpendApprovalProps {
    SpendApprovalProps::new(
        SpendItem::new("Tarn 22 L daypack", "Northfold Supply")
            .detail(Some("Navy".to_owned()))
            .image(picture(44, 44, [200, 210, 220], [30, 36, 52])),
        128.0,
        100.0,
    )
    .agent(Some("Shopping agent".to_owned()))
    .suggested_limit(Some(150.0))
    .reason(Some(
        "It is the only waterproof one that fits your 16 in laptop and arrives before your trip. The next option is \
         $149 and lands a day late."
            .to_owned(),
    ))
    .expires_in(Some(300))
    .on_approve(|_, reply| reply.done(None))
    .on_decline(|| {})
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Spend approval",
        "An agent asks to spend past a limit: the overrun on a meter and in words, a countdown, Approve or Decline.",
        [
            example("Spend approval", spend_approval(request())),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(spend_approval(request().status(Some(SpendStatus::Approved))))
                    .child(spend_approval(request().status(Some(SpendStatus::Declined))))
                    .child(spend_approval(
                        request()
                            .expires_in(Some(25))
                            .on_approve(|_, reply| reply.failed("The wallet did not answer.")),
                    ))
                    .child(spend_approval(request().status(Some(SpendStatus::Expired)))),
            ),
        ],
    )
    .into_element()
}

/// Lets the countdown run, then approves.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_secs(2));
    s.settle()?;
    click_named(s, "spend-approval-approve")?;
    s.frame("approved")?;
    Ok(())
}
