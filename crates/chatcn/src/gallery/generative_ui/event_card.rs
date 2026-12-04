//! Event card: a calendar event in two zones, an overlap warning, compact agenda rows and every state.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::composer::ScheduleZone;
use crate::composer::zone::time_of;
use crate::gallery::{click_named, example, page_frame};
use crate::generative_ui::{EventAttendee, EventCardProps, EventConflict, EventLayout, EventStatus, Rsvp, event_card};

/// 2026-10-29T14:00Z, a Thursday.
pub const REVIEW_START: i64 = 1_793_282_400;
/// 45 minutes later.
pub const REVIEW_END: i64 = 1_793_285_100;

/// The checkout review: Lisbon, with the organiser in New York.
#[must_use]
pub fn review() -> EventCardProps {
    EventCardProps::new("Checkout redesign review", time_of(REVIEW_START), time_of(REVIEW_END))
        .time_zone(Some(ScheduleZone::eu("Europe/Lisbon", 0)))
        .secondary_time_zone(Some(ScheduleZone::us("America/New_York", -300)))
        .secondary_time_zone_label(Some("New York".to_owned()))
        .video_url(Some("https://meet.google.com/kxp-qwer-tyu".to_owned()))
        .video_label(Some("Google Meet".to_owned()))
        .location(Some("Room 3B, Rua da Prata 80".to_owned()))
        .location_href(Some("https://www.openstreetmap.org/search?query=Rua%20da%20Prata%2080".to_owned()))
        .calendar(Some("Work".to_owned()))
        .description(Some(
            "Walk through the new one-page checkout, the address autocomplete and the saved-card flow before the A/B test."
                .to_owned(),
        ))
        .attendees(vec![
            EventAttendee::new("Maya Okafor").status(Some(Rsvp::Accepted)).organizer(true),
            EventAttendee::new("Jonas Weber").status(Some(Rsvp::Accepted)),
            EventAttendee::new("Inês Duarte").status(Some(Rsvp::Tentative)),
            EventAttendee::new("Ravi Shah").status(Some(Rsvp::Declined)),
            EventAttendee::new("Lena Park"),
            EventAttendee::new("Tom\u{e1}s Silva").status(Some(Rsvp::Accepted)),
        ])
        .on_rsvp_change(|_, reply| reply.done(None))
        .on_join(|_| {})
        .on_open_url(|_| {})
        .on_add_to_calendar(|_, _| {})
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
    let clash = review().conflicts(vec![
        EventConflict::new("Design sync", Some("14:00 to 15:00".to_owned())),
        EventConflict::new("1:1 with Maya", Some("14:30 to 15:00".to_owned())),
    ]);
    let summit = EventCardProps::new("Web Summit", time_of(1_794_182_400), time_of(1_794_528_000))
        .all_day(true)
        .location(Some("FIL, Parque das Na\u{e7}\u{f5}es".to_owned()))
        .default_rsvp(Some(Rsvp::Accepted));
    let cancelled = review()
        .title(
            "Quarterly planning offsite with the whole payments and checkout group, including partner teams".to_owned(),
        )
        .status(EventStatus::Cancelled);
    page_frame(
        "Event card",
        "A calendar event: when in your zone and theirs, where, who is coming, a reply that rolls back if it fails, and Add to calendar.",
        [
            example("Calendar event", event_card(review())),
            example("Overlap warning", event_card(clash)),
            example(
                "Compact rows",
                column()
                    .child(event_card(review().layout(EventLayout::Compact).rsvp(Some(Rsvp::Accepted))))
                    .child(event_card(summit.layout(EventLayout::Compact))),
            ),
            example(
                "States",
                column()
                    .child(event_card(EventCardProps::default().loading(true)))
                    .child(event_card(
                        EventCardProps::default()
                            .title("Review".to_owned())
                            .error(Some("Google Calendar stopped answering. Reconnect it in Settings.".to_owned()))
                            .on_retry(|| {}),
                    ))
                    .child(event_card(EventCardProps::default().empty(Some(
                        "Nobody on the team is free for 45 minutes on Thursday. Try Friday morning.".to_owned(),
                    ))))
                    .child(event_card(cancelled)),
            ),
        ],
    )
    .into_element()
}

/// Opens the guest list.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "event-card-guests-toggle")?;
    s.frame("guests")?;
    Ok(())
}
