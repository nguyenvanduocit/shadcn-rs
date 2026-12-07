//! Flight options page: three flights on one clock, a short connection, fares, Hold and Book.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{Connection, Fare, FlightOption, FlightOptionsProps, FlightSelection, flight_options};
use crate::gallery::{click_named, example, page_frame};

/// Lisbon to San Francisco on Thu 12 Nov.
#[must_use]
pub fn results() -> Vec<FlightOption> {
    let fares = |id: &str, base: f64| {
        vec![
            Fare::new(format!("{id}-light"), "Light", base)
                .includes(vec!["Personal item".to_owned()])
                .excludes(vec!["Checked bag".to_owned()]),
            Fare::new(format!("{id}-classic"), "Classic", base + 90.0)
                .includes(vec!["Personal item".to_owned(), "Checked bag".to_owned()])
                .seats_left(Some(3)),
        ]
    };
    vec![
        FlightOption::new("tap", "TAP", ("LIS", "10:05"), ("SFO", "13:40"), 935)
            .flights(Some("TP237".to_owned()))
            .fares(fares("tap", 612.0)),
        FlightOption::new("united", "United", ("LIS", "07:00"), ("SFO", "12:10"), 790)
            .connections(vec![Connection::new("EWR", 455, 45).city(Some("Newark".to_owned()))])
            .fares(fares("united", 655.0)),
        FlightOption::new("klm", "KLM", ("LIS", "18:20"), ("SFO", "11:55"), 1_355)
            .arrives_days(1)
            .connections(vec![
                Connection::new("AMS", 170, 600)
                    .city(Some("Amsterdam".to_owned()))
                    .overnight(true),
            ])
            .fares(fares("klm", 540.0)),
    ]
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Flight options",
        "Every flight on one clock, waits that are a problem said in words, fares side by side, Hold and Book.",
        [
            example(
                "Flight options",
                flight_options(
                    FlightOptionsProps::new("Lisbon to San Francisco", results())
                        .description(Some("Thu 12 Nov, 1 adult".to_owned()))
                        .currency("EUR".to_owned())
                        .hold_for(Some(1_440))
                        .on_hold(|_, reply| reply.done(None))
                        .on_book(|_, reply| reply.done(None)),
                ),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(flight_options(
                        FlightOptionsProps::new("Lisbon to San Francisco", results())
                            .currency("EUR".to_owned())
                            .default_selection(Some(FlightSelection::new("klm", "klm-light")))
                            .on_book(|_, reply| reply.failed("The fare changed while you chose. Nothing was charged.")),
                    ))
                    .child(flight_options(FlightOptionsProps::new("Lisbon to Porto", Vec::new())))
                    .child(flight_options(FlightOptionsProps::default().loading(true)))
                    .child(flight_options(
                        FlightOptionsProps::default()
                            .error(Some("The search timed out.".to_owned()))
                            .on_retry(|| {}),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Pick a flight, hold it, book it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "flight-options-option")?;
    s.frame("picked")?;
    click_named(s, "flight-options-hold-button")?;
    s.frame("held")?;
    click_named(s, "flight-options-book")?;
    s.frame("booked")?;
    Ok(())
}
