//! Price watch page: a step chart of a headphone's price, the alert line, Watch and Buy.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{PricePoint, PriceWatchProps, price_watch};
use crate::gallery::{click_named, example, page_frame};

/// Sixty days of a price that dips twice.
#[must_use]
pub fn history() -> Vec<PricePoint> {
    let prices = [
        249.0, 249.0, 229.0, 229.0, 249.0, 199.0, 199.0, 219.0, 239.0, 239.0, 229.0, 229.0,
    ];
    prices
        .iter()
        .enumerate()
        .map(|(i, p)| PricePoint::new(format!("2026-10-{:02}", i.saturating_mul(2).saturating_add(1)), *p))
        .collect()
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Price watch",
        "A price's history as steps, the alert line, and how often the alert would have fired.",
        [
            example(
                "Price watch",
                price_watch(
                    PriceWatchProps::new("Halcyon H2 headphones", history())
                        .merchant(Some("Northfold Audio".to_owned()))
                        .default_target(Some(210.0))
                        .on_watch(|_, reply| reply.done(None))
                        .on_stop(|_, reply| reply.done(None))
                        .on_buy(|_, reply| reply.done(None)),
                ),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(price_watch(
                        PriceWatchProps::new("Halcyon H2 headphones", history())
                            .default_target(Some(150.0))
                            .default_watching(true),
                    ))
                    .child(price_watch(
                        PriceWatchProps::new("Halcyon H2 headphones", history())
                            .default_target(Some(240.0))
                            .on_buy(|_, reply| reply.failed("The store didn't answer. Nothing was charged.")),
                    ))
                    .child(price_watch(
                        PriceWatchProps::new("New arrival", Vec::new()).price(Some(89.0)),
                    ))
                    .child(price_watch(PriceWatchProps::default().loading(true)))
                    .child(price_watch(
                        PriceWatchProps::default()
                            .error(Some("The price service timed out.".to_owned()))
                            .on_retry(|| {}),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Nudge the alert down, then watch.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "price-watch-lower")?;
    s.frame("lowered")?;
    click_named(s, "price-watch-action")?;
    s.frame("watching")?;
    Ok(())
}
