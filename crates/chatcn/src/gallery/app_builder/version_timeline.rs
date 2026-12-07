//! The booking page's versions: preview, restore with a confirm, compare two with a wipe, and the timeline's states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Color, Element, IntoElement, Scenario, ScenarioError, Signal, div};

use super::{PAGE, Palette, booking_page, kiln, labelled};
use crate::app_builder::{AppVersion, VersionChanges, VersionStatus, VersionTimelineProps, version_timeline};
use crate::computer_use::Screen;
use crate::gallery::{click_named, example, page_frame};

/// The time the demo tells ages against: 2026-11-04 18:00 UTC.
pub(crate) const NOW: i64 = 1_793_815_200_000;

fn slate() -> Palette {
    Palette {
        primary: Color::hex(0x33_4155),
        tint: Color::hex(0xe2_e8f0),
        ..kiln()
    }
}

/// The demo's versions, newest first.
pub(crate) fn versions() -> Vec<AppVersion> {
    let warm = Screen::new(|| booking_page(kiln).into_element());
    let cool = Screen::new(|| booking_page(slate).into_element());
    let min = |m: i64| NOW.saturating_sub(m.saturating_mul(60_000));
    vec![
        AppVersion {
            summary: Some("Waitlist button on full classes".to_owned()),
            changes: Some(VersionChanges {
                added: 64,
                removed: 8,
                files: 3,
            }),
            thumbnail: Some(warm.clone()),
            ..AppVersion::new("v6", 6, "Let people join a waitlist when a class is full", min(4))
        },
        AppVersion {
            status: VersionStatus::Failed,
            error: Some("Type error in app/classes/[id]/page.tsx".to_owned()),
            ..AppVersion::new("v5", 5, "Add a class detail page", min(22))
        },
        AppVersion {
            summary: Some("Warm palette, rounder cards".to_owned()),
            changes: Some(VersionChanges {
                added: 31,
                removed: 27,
                files: 2,
            }),
            thumbnail: Some(warm),
            published: true,
            ..AppVersion::new("v4", 4, "Make it feel warmer, like a ceramics studio", min(95))
        },
        AppVersion {
            summary: Some("Class grid with prices".to_owned()),
            changes: Some(VersionChanges {
                added: 120,
                removed: 4,
                files: 4,
            }),
            thumbnail: Some(cool.clone()),
            ..AppVersion::new("v3", 3, "Show this week's classes with prices", min(180))
        },
        AppVersion {
            thumbnail: Some(cool),
            ..AppVersion::new("v2", 2, "A booking page for a pottery studio", min(60 * 26))
        },
    ]
}

/// The demo, then the states.
pub fn render() -> Element {
    component(|| {
        let current: Signal<Option<String>> = Signal::new(Some("v6".to_owned()));
        let restoring: Signal<Option<String>> = Signal::new(None);
        page_frame(
            "Version timeline",
            "Every version on one rail with the prompt that made it. Preview one, restore it after a confirm, or \
             compare two with a wipe.",
            [
                example(
                    "The booking page's history",
                    div().width(420.0).child(
                        version_timeline(move || {
                            VersionTimelineProps::default()
                                .versions(versions())
                                .current_id(current.get())
                                .restoring_id(restoring.get())
                                .now(Some(NOW))
                                .thumbnail_width(PAGE.0)
                                .on_restore(move |id| {
                                    restoring.set(None);
                                    current.set(Some(id));
                                })
                        })
                        .default_value(Some("v6".to_owned())),
                    ),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .gap(16.0)
                        .align_items(Align::Start)
                        .child(labelled(
                            "Restoring",
                            div().width(360.0).child(version_timeline(
                                VersionTimelineProps::default()
                                    .versions(versions())
                                    .current_id(Some("v6".to_owned()))
                                    .restoring_id(Some("v4".to_owned()))
                                    .now(Some(NOW))
                                    .thumbnail_width(PAGE.0),
                            )),
                        ))
                        .child(labelled(
                            "Loading",
                            div()
                                .width(240.0)
                                .child(version_timeline(VersionTimelineProps::default().loading(true))),
                        ))
                        .child(labelled(
                            "No versions",
                            div()
                                .width(240.0)
                                .child(version_timeline(VersionTimelineProps::default())),
                        ))
                        .child(labelled(
                            "Could not load",
                            div().width(240.0).child(version_timeline(
                                VersionTimelineProps::default()
                                    .error(Some("History is unavailable offline.".to_owned())),
                            )),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Preview an older version, then ask to restore it and cancel.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "version-timeline-restore")?;
    s.frame("confirm")?;
    click_named(s, "version-timeline-cancel")?;
    s.frame("cancelled")?;
    click_named(s, "version-timeline-compare")?;
    s.frame("comparing")?;
    Ok(())
}
