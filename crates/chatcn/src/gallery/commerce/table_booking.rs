//! Table booking page: a week of times, the party stepper, a full day with the waitlist.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{BookingDay, Restaurant, Slot, TableBookingProps, TableSelection, table_booking};
use crate::gallery::{click_named, example, page_frame};

/// Four evenings at Casa Loureiro.
#[must_use]
pub fn week() -> Vec<BookingDay> {
    let evening = |big: u32| {
        vec![
            Slot::new("18:30", 6),
            Slot::new("19:00", big),
            Slot::new("19:30", 4).left(Some(1)),
            Slot::new("20:00", 2),
            Slot::new("21:00", big).area(Some("Terrace".to_owned())),
        ]
    };
    vec![
        BookingDay::new("2026-11-19", evening(8)),
        BookingDay::new("2026-11-20", evening(4)),
        BookingDay::new("2026-11-21", vec![Slot::new("21:30", 2).left(Some(1))]),
        BookingDay::new("2026-11-22", Vec::new()).closed(true),
    ]
}

fn casa() -> Restaurant {
    Restaurant::new("Casa Loureiro")
        .cuisine(Some("Portuguese, small plates".to_owned()))
        .area(Some("Principe Real".to_owned()))
        .price(Some("€€".to_owned()))
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Table booking",
        "Times that cannot seat the party strike through; each day shows how much is free.",
        [
            example(
                "Table booking",
                table_booking(
                    TableBookingProps::new(casa(), week())
                        .default_party(4)
                        .requested(Some("19:30".to_owned()))
                        .policy(Some(
                            "A €10 a head deposit holds the table; it comes off the bill.".to_owned(),
                        ))
                        .on_book(|_, answer| answer.done(Some("CL-7Q2M".to_owned())))
                        .on_waitlist(|_, reply| reply.done(None)),
                ),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(table_booking(
                        TableBookingProps::new(casa(), week())
                            .default_party(2)
                            .default_selection(Some(TableSelection::new("2026-11-19", "19:30")))
                            .on_book(|_, answer| answer.failed("That table was just taken. Pick another time.")),
                    ))
                    .child(table_booking(
                        TableBookingProps::new(casa(), week())
                            .default_party(6)
                            .default_selection(Some(TableSelection::new("2026-11-21", "21:30")))
                            .on_waitlist(|_, reply| reply.done(None)),
                    ))
                    .child(table_booking(
                        TableBookingProps::new(casa(), week()).default_party(8).max_party(8),
                    ))
                    .child(table_booking(TableBookingProps::default().loading(true)))
                    .child(table_booking(
                        TableBookingProps::default()
                            .error(Some("The booking system is down.".to_owned()))
                            .on_retry(|| {}),
                    ))
                    .child(table_booking(TableBookingProps::new(casa(), week()).disabled(true))),
            ),
        ],
    )
    .into_element()
}

/// Pick a time, then book.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "table-booking-time")?;
    s.frame("picked")?;
    click_named(s, "table-booking-book")?;
    s.frame("booked")?;
    Ok(())
}
