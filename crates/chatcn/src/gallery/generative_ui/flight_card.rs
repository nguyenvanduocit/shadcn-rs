//! Flight card: a return trip, compact one-way options, and every state.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::{click_named, example, page_frame};
use crate::generative_ui::{
    FlightBaggage, FlightCardProps, FlightLayout, FlightLeg, FlightPlace, FlightSegment, FlightStop, flight_card,
};

fn at(code: &str, time: &str, city: &str) -> FlightPlace {
    FlightPlace::new(code, time).city(Some(city.to_owned()))
}

/// Lisbon to San Francisco and back, through Newark.
#[must_use]
pub fn return_trip() -> FlightCardProps {
    let out = FlightLeg::new(
        "TAP Air Portugal",
        at("LIS", "07:15", "Lisbon"),
        at("SFO", "14:40", "San Francisco"),
        1045,
    )
    .label(Some("Outbound".to_owned()))
    .date(Some("Thu, Nov 12".to_owned()))
    .stops(vec![FlightStop::new("EWR", 105).city(Some("Newark".to_owned()))])
    .segments(vec![
        FlightSegment::new(
            "TP 201",
            at("LIS", "07:15", "Lisbon"),
            at("EWR", "10:05", "Newark"),
            470,
        )
        .aircraft(Some("Airbus A330-900".to_owned())),
        FlightSegment::new(
            "UA 1532",
            at("EWR", "11:50", "Newark"),
            at("SFO", "14:40", "San Francisco"),
            410,
        )
        .carrier("United".to_owned()),
    ]);
    let back = FlightLeg::new(
        "TAP Air Portugal",
        at("SFO", "21:30", "San Francisco"),
        at("LIS", "20:05", "Lisbon").day_offset(1),
        755,
    )
    .label(Some("Return".to_owned()))
    .date(Some("Sun, Nov 22".to_owned()))
    .stops(vec![FlightStop::new("EWR", 50).city(Some("Newark".to_owned()))]);
    FlightCardProps::new(vec![out, back], 1184.0)
        .currency("EUR".to_owned())
        .price_note(Some("Round trip, 1 adult".to_owned()))
        .cabin(Some("Economy".to_owned()))
        .fare_name(Some("Classic".to_owned()))
        .baggage(Some(FlightBaggage {
            carry_on: 1,
            checked: 1,
        }))
        .seats_left(Some(4))
}

fn one_way(
    dep: &str,
    arr: &str,
    minutes: u32,
    stops: Vec<FlightStop>,
    price: f64,
    badge: Option<&str>,
) -> FlightCardProps {
    FlightCardProps::new(
        vec![
            FlightLeg::new(
                "TAP Air Portugal",
                at("LIS", dep, "Lisbon"),
                at("JFK", arr, "New York"),
                minutes,
            )
            .stops(stops),
        ],
        price,
    )
    .currency("EUR".to_owned())
    .badge(badge.map(str::to_owned))
    .layout(FlightLayout::Compact)
    .select_label(Some("Select".to_owned()))
}

fn column() -> gui::Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
}

/// The page.
#[must_use]
pub fn render() -> Element {
    let overnight = FlightCardProps::new(
        vec![
            FlightLeg::new(
                "Turkish Airlines",
                at("LIS", "22:40", "Lisbon"),
                at("SIN", "23:55", "Singapore").day_offset(1),
                1755,
            )
            .stops(vec![
                FlightStop::new("IST", 45).city(Some("Istanbul".to_owned())),
                FlightStop::new("DXB", 610)
                    .city(Some("Dubai".to_owned()))
                    .overnight(true),
            ]),
        ],
        912.0,
    )
    .currency("EUR".to_owned())
    .baggage(Some(FlightBaggage::default()));
    page_frame(
        "Flight card",
        "A flight option: times and airports on a drawn route line, stops with their layovers, price, bags and one Select.",
        [
            example("Return trip", flight_card(return_trip())),
            example(
                "Compact options",
                column()
                    .child(flight_card(one_way("06:05", "08:50", 525, Vec::new(), 412.0, Some("Fastest"))))
                    .child(flight_card(
                        one_way("09:40", "16:15", 755, vec![FlightStop::new("BOS", 80)], 348.0, Some("Cheapest"))
                            .selected(Some(true)),
                    ))
                    .child(flight_card(one_way("13:20", "19:35", 675, vec![FlightStop::new("EWR", 95)], 389.0, None))),
            ),
            example(
                "States",
                column()
                    .child(flight_card(FlightCardProps::default().loading(true)))
                    .child(flight_card(
                        return_trip()
                            .error(Some("This fare expired while you were looking. Search again for current prices.".to_owned()))
                            .on_retry(|| {}),
                    ))
                    .child(flight_card(FlightCardProps::default().empty(Some(
                        "No flights from Lisbon to Ponta Delgada on Dec 24. Try Dec 23 or 26.".to_owned(),
                    ))))
                    .child(flight_card(overnight)),
            ),
        ],
    )
    .into_element()
}

/// Opens the outbound leg's details, then selects the trip.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "flight-card-details-toggle")?;
    s.frame("details")?;
    click_named(s, "flight-card-select")?;
    s.frame("selected")?;
    Ok(())
}
