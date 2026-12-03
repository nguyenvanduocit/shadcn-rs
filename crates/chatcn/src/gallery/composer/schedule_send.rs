//! Schedule send: an ops lead turns an ask into a weekly digest. Weekly, then Monday morning, then Schedule, with
//! Undo right after. The clock is fixed (Wed 4 Nov 2026, 14:05 in Lisbon) so the page reads the same every run.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text_bound};

use crate::composer::{Repeat, Schedule, ScheduleSendProps, ScheduleZone, SendStatus, schedule_send};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// Wed 4 Nov 2026, 14:05 in Lisbon.
#[must_use]
pub fn wednesday() -> SystemTime {
    at(1_793_801_100)
}

/// `secs` after the epoch.
fn at(secs: u64) -> SystemTime {
    UNIX_EPOCH.checked_add(Duration::from_secs(secs)).unwrap_or(UNIX_EPOCH)
}

/// The page's props: Lisbon, the fixed clock.
#[must_use]
pub fn lisbon() -> ScheduleSendProps {
    ScheduleSendProps::default()
        .zone(ScheduleZone::new("Europe/Lisbon", 0))
        .now(Some(wednesday()))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let last = Signal::new(String::new());
        let demo = div()
            .width(640.0)
            .padding_top(360.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(
                schedule_send(lisbon().on_submit(move |s| {
                    last.set(match s.schedule {
                        Some(_) => format!("Queued: {}", s.text),
                        None => format!("Sent: {}", s.text),
                    });
                }))
                .default_draft(
                    "Summarize last week's incidents from #ops-alerts: what broke, who fixed it, what is still open. \
                     Post it in #eng-leads.",
                ),
            )
            .child(
                text_bound(move || last.get())
                    .named("schedule-send-sent")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        let tomorrow = at(1_793_801_100 + 68_100);
        let late = at(1_793_812_800);
        let states = div()
            .width(640.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(schedule_send(lisbon()))
            .child(schedule_send(lisbon()).default_value(Some(Schedule::new(tomorrow, Repeat::None))))
            .child(
                schedule_send(lisbon())
                    .default_value(Some(Schedule::new(tomorrow, Repeat::Weekdays)))
                    .default_draft("Morning summary of open tickets"),
            )
            .child(schedule_send(lisbon().now(Some(late))))
            .child(schedule_send(lisbon().status(SendStatus::Streaming)))
            .child(schedule_send(lisbon().disabled(true)));
        page_frame(
            "Schedule send",
            "Run a prompt later or on a schedule: presets with the real time they mean, a custom time, repeat, the \
             time zone written out, and Undo right after.",
            [example("Schedule send", demo), example("States", states)],
        )
    })
    .into_element()
}

/// The panel, a preset, then Schedule and the notice with Undo.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("default")?;
    crate::gallery::click_named(s, "schedule-send-later")?;
    s.wait(Duration::from_millis(250));
    s.frame("panel")?;
    crate::gallery::click_named(s, "schedule-preset")?;
    s.wait(Duration::from_millis(250));
    s.frame("set")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.wait(Duration::from_millis(250));
    s.frame("scheduled")?;
    Ok(())
}
