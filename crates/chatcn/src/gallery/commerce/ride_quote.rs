//! Ride quote page: options on one clock, busy pricing, a moved price, the driver card.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{Place, RideDriver, RideOption, RideQuoteProps, ride_quote};
use crate::gallery::{click_named, example, page_frame};

/// Three rides to the airport.
#[must_use]
pub fn quotes() -> Vec<RideOption> {
    vec![
        RideOption::new("pool", "Shared", 9, 31, 11.4).detail(Some("Up to 2 stops".to_owned())),
        RideOption::new("x", "Comfort", 3, 19, 17.9).seats(Some(4)),
        RideOption::new("xl", "XL", 14, 19, 24.5)
            .seats(Some(6))
            .price_max(Some(28.0)),
    ]
}

fn base(options: Vec<RideOption>) -> RideQuoteProps {
    RideQuoteProps::new(
        Place::new("Rua da Prata 112").detail(Some("Baixa".to_owned())),
        Place::new("Lisbon Airport, Terminal 1"),
        options,
    )
    .distance(Some("9 km".to_owned()))
    .currency("EUR".to_owned())
    .now(Some("09:40".to_owned()))
}

fn driver() -> RideDriver {
    RideDriver::new("Marta", "Silver Toyota Corolla", "AX-21-PL")
        .rating(Some(4.9))
        .pickup_in(Some(3))
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Ride quote",
        "Waiting and riding on one clock, arrival times in words, and the driver once booked.",
        [
            example(
                "Ride quote",
                ride_quote(
                    base(quotes())
                        .on_request(|_, answer| answer.done(Some(driver())))
                        .on_call(|| {})
                        .on_message(|| {})
                        .on_cancel(|| {}),
                ),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(ride_quote(
                        base(quotes()).driver(Some(driver())).on_call(|| {}).on_cancel(|| {}),
                    ))
                    .child(ride_quote(
                        base(
                            quotes()
                                .into_iter()
                                .map(|o| {
                                    if o.id == "x" {
                                        o.busy(Some(1.4)).was(Some(16.5))
                                    } else {
                                        o
                                    }
                                })
                                .collect(),
                        )
                        .default_value(Some("x".to_owned()))
                        .on_request(|_, answer| answer.failed("No driver accepted. Nothing was charged.")),
                    ))
                    .child(ride_quote(base(Vec::new())))
                    .child(ride_quote(base(quotes()).disabled(true)))
                    .child(ride_quote(RideQuoteProps::default().loading(true)))
                    .child(ride_quote(
                        RideQuoteProps::default()
                            .error(Some("Prices didn't load.".to_owned()))
                            .on_retry(|| {}),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Book the default ride.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "ride-quote-book")?;
    s.frame("driver")?;
    Ok(())
}
