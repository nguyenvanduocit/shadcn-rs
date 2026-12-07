//! Merchant badge page: a verified store inline, a store not verified, a lookalike site, the card on its own.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};

use crate::commerce::{MerchantBadgeProps, MerchantFact, MerchantLayout, MerchantPolicy, Trust, merchant_badge};
use crate::gallery::{click_named, example, page_frame};

/// Northfold Supply, verified.
#[must_use]
pub fn northfold() -> MerchantBadgeProps {
    MerchantBadgeProps::new("Northfold Supply")
        .domain(Some("shop.northfold.co".to_owned()))
        .trust(Trust::Verified)
        .verified_by(Some("the Merchant Registry".to_owned()))
        .since(Some("2014".to_owned()))
        .rating(Some(4.7))
        .review_count(Some(12_040))
        .facts(vec![
            MerchantFact::new("Ships from", "Portland, OR"),
            MerchantFact::new("Returns", "30 days, free"),
        ])
        .policies(vec![MerchantPolicy::new(
            "Returns",
            "https://shop.northfold.co/returns",
        )])
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Merchant badge",
        "Who runs the store, in words: verified, not verified, or a store to check.",
        [
            example(
                "Merchant badge",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .child(text("The Tarn 22 L is $138 at"))
                    .child(merchant_badge(northfold())),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(merchant_badge(
                        MerchantBadgeProps::new("Trail Outlet").domain(Some("trail-outlet.shop".to_owned())),
                    ))
                    .child(merchant_badge(
                        MerchantBadgeProps::new("Northfold Outlet")
                            .domain(Some("northfold-outlet.shop".to_owned()))
                            .trust(Trust::Warning)
                            .warning(Some("Registered 9 days ago, and not by Northfold Supply.".to_owned()))
                            .layout(MerchantLayout::Card),
                    ))
                    .child(merchant_badge(northfold().layout(MerchantLayout::Card)))
                    .child(merchant_badge(MerchantBadgeProps::new("Corner Books"))),
            ),
        ],
    )
    .into_element()
}

/// Open the card from the badge.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "merchant-badge")?;
    s.frame("open")?;
    Ok(())
}
