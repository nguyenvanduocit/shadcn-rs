//! Contact card: a person, two businesses (open now, closing soon) and every state.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::composer::ScheduleZone;
use crate::gallery::{click_named, example, page_frame};
use crate::generative_ui::{ContactCardProps, ContactHours, ContactKind, ContactLayout, ContactLink, contact_card};

/// The scripted clock: Monday 2026-06-15, 12:00 UTC.
fn pinned() -> Option<std::time::SystemTime> {
    Some(gui::clock::script_epoch())
}

/// A staff engineer in Lagos, seen from Lisbon.
#[must_use]
pub fn amara() -> ContactCardProps {
    ContactCardProps::new("Amara Nwosu")
        .pronouns(Some("she/her".to_owned()))
        .job_title(Some("Staff engineer, payments".to_owned()))
        .company(Some("Fieldnote".to_owned()))
        .email(Some("amara.nwosu@fieldnote.studio".to_owned()))
        .phone(Some("+234 803 555 0142".to_owned()))
        .links(vec![
            ContactLink::new("Website", "https://fieldnote.studio"),
            ContactLink::new("GitHub", "https://github.com"),
        ])
        .time_zone(Some(ScheduleZone::fixed("Africa/Lagos", 60)))
        .my_time_zone(Some(ScheduleZone::us("America/Los_Angeles", -480)))
        .now(pinned())
        .on_open_url(|_| {})
}

fn week(open: &str, close: &str) -> Vec<ContactHours> {
    (1..=6).map(|d| ContactHours::new(d, open, close)).collect()
}

/// A bakery, open now.
#[must_use]
pub fn bakery() -> ContactCardProps {
    ContactCardProps::new("Padaria Ribeiro")
        .kind(ContactKind::Business)
        .category(Some("Bakery".to_owned()))
        .company(Some("Pr\u{ed}ncipe Real".to_owned()))
        .rating(Some(4.7))
        .review_count(Some(1284))
        .phone(Some("+351 21 342 5590".to_owned()))
        .address(Some("Rua Dom Pedro V 57, 1250-092 Lisboa".to_owned()))
        .links(vec![ContactLink::new("Menu", "https://example.com/menu")])
        .time_zone(Some(ScheduleZone::eu("Europe/Lisbon", 0)))
        .hours(week("07:00", "19:00"))
        .now(pinned())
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
    let clinic = ContactCardProps::new("Cl\u{ed}nica Veterin\u{e1}ria do Rato")
        .kind(ContactKind::Business)
        .category(Some("Veterinary clinic".to_owned()))
        .email(Some("geral@vetrato.pt".to_owned()))
        .phone(Some("+351 21 388 1200".to_owned()))
        .address(Some("Largo do Rato 3, Lisboa".to_owned()))
        .time_zone(Some(ScheduleZone::eu("Europe/Lisbon", 0)))
        .hours(week("09:00", "13:30"))
        .now(pinned());
    page_frame(
        "Contact card",
        "A person with their local time, or a business with whether it is open now. Every value copies.",
        [
            example("Person", contact_card(amara())),
            example(
                "Business",
                column().child(contact_card(bakery())).child(contact_card(clinic)),
            ),
            example(
                "States",
                column()
                    .child(contact_card(amara().layout(ContactLayout::Compact)))
                    .child(contact_card(bakery().layout(ContactLayout::Compact)))
                    .child(contact_card(ContactCardProps::new("").loading(true)))
                    .child(contact_card(
                        ContactCardProps::new("Kenji").error(Some(
                            "The directory needs you to sign in again. Reconnect Google Workspace in Settings, then try again."
                                .to_owned(),
                        ))
                        .on_retry(|| {}),
                    ))
                    .child(contact_card(ContactCardProps::new("").empty(Some(
                        "Nobody called Joaquim works at Fieldnote. Did you mean Joaquina Prates in finance?".to_owned(),
                    )))),
            ),
        ],
    )
    .into_element()
}

/// Opens the bakery's hours.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "contact-card-hours-toggle")?;
    s.frame("hours")?;
    Ok(())
}
