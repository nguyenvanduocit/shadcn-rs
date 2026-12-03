//! Agent schedule: weekdays at 09:00 in Berlin with the next five runs; then every 15 minutes in UTC, monthly in
//! Kolkata and a paused Friday schedule in New York.

use std::time::{Duration, SystemTime};

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::agents::{AgentScheduleProps, AgentScheduleValue, agent_schedule};
use crate::composer::ScheduleZone;
use crate::gallery::agents::samples::stack;
use crate::gallery::{click_named, example, page_frame};

/// Thursday 29 October 2026, 09:40 UTC: the page's "now".
fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(1_793_266_800))
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

fn props() -> AgentScheduleProps {
    AgentScheduleProps::default()
        .time_zones(vec![
            ScheduleZone::fixed("UTC", 0),
            ScheduleZone::eu("Europe/Berlin", 60),
            ScheduleZone::us("America/New_York", -300),
            ScheduleZone::fixed("Asia/Kolkata", 330),
        ])
        .now(Some(now()))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let value = Signal::new(AgentScheduleValue::new("0 9 * * 1-5", "Europe/Berlin"));
        let live = stack(450.0, 0.0).child(agent_schedule(props()).model(value));
        let states = stack(768.0, 32.0)
            .child(agent_schedule(props()).default_value(AgentScheduleValue::new("*/15 * * * *", "UTC")))
            .child(agent_schedule(props()).default_value(AgentScheduleValue::new("0 6 1 * *", "Asia/Kolkata")))
            .child(
                agent_schedule(props())
                    .default_value(AgentScheduleValue::new("30 17 * * 5", "America/New_York").enabled(false)),
            );
        page_frame(
            "Agent schedule",
            "When an agent runs on its own: plain words or cron, a time zone, and the next runs in that zone.",
            [example("Agent schedule", live), example("States", states)],
        )
    })
    .into_element()
}

/// The field takes focus.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "agent-schedule-input")?;
    s.frame("focused")?;
    Ok(())
}
