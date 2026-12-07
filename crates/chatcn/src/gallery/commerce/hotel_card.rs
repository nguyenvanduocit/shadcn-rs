//! Hotel card page: the cancellation timeline, the sums, photos, sold out.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{CancelPhase, HotelCardProps, ProductPhoto, Refund, hotel_card};
use crate::gallery::content::picture;
use crate::gallery::{click_named, example, page_frame};

fn photos() -> Vec<ProductPhoto> {
    [
        ([226, 214, 196], [120, 96, 72]),
        ([200, 216, 232], [40, 64, 96]),
        ([220, 220, 210], [90, 90, 80]),
    ]
    .into_iter()
    .filter_map(|(a, b)| picture(400, 180, a, b))
    .map(ProductPhoto::new)
    .collect()
}

/// Casa do Miradouro, three nights, seen on 13 Nov.
#[must_use]
pub fn miradouro() -> HotelCardProps {
    HotelCardProps::new("Casa do Miradouro", "2026-11-19", "2026-11-22", 186.0)
        .area(Some("Alfama, Lisbon".to_owned()))
        .stars(Some(4))
        .score(Some(9.1))
        .score_word(Some("Superb".to_owned()))
        .review_count(Some(1_284))
        .photos(photos())
        .guests(Some("2 adults".to_owned()))
        .room(Some("Double room, river view".to_owned()))
        .taxes(54.6)
        .searched_nightly(Some(198.0))
        .now(Some("2026-11-13T09:00".to_owned()))
        .cancellation(vec![
            CancelPhase::new("2026-11-15T23:59", Refund::Full),
            CancelPhase::new("2026-11-18T12:00", Refund::Partial),
        ])
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Hotel card",
        "Where you stand on cancelling today, the nightly price and the sums, and the photos.",
        [
            example(
                "Hotel card",
                hotel_card(miradouro().on_reserve(|reply| reply.done(None))),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(hotel_card(
                        miradouro()
                            .now(Some("2026-11-16T10:00".to_owned()))
                            .on_reserve(|reply| {
                                reply.failed("The room was taken while you looked. Nothing was charged.")
                            }),
                    ))
                    .child(hotel_card(miradouro().sold_out(true)))
                    .child(hotel_card(miradouro().photos(Vec::new()).cancellation(Vec::new())))
                    .child(hotel_card(HotelCardProps::default().loading(true)))
                    .child(hotel_card(
                        HotelCardProps::default()
                            .error(Some("The hotel feed timed out.".to_owned()))
                            .on_retry(|| {}),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Open the sums, then reserve.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "hotel-card-total")?;
    s.frame("sums")?;
    click_named(s, "hotel-card-reserve")?;
    s.frame("reserved")?;
    Ok(())
}
