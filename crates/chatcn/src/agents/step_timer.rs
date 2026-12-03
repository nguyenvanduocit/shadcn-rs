//! Step timer: how long an agent step has run, ticking once a second while it runs, then how long it took, in
//! tabular figures so the width holds still. Keep one mounted across running and done and it measures the step
//! itself; give `duration` (and `started_at`) when the caller knows them.
//!
//! While it runs it is a timer (not announced on each tick); it carries the ISO 8601 duration for readers.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{ComponentElement, Computed, Role, div, text_bound};

use crate::agents::parts::{format_step_duration, live_seconds, use_step_clock};
use crate::theme::use_chatcn;

/// What a step timer shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct StepTimerProps {
    /// It ticks while true.
    pub running: bool,
    /// When the step started, on `gui::clock`; when it first ran here when `None`.
    pub started_at: Option<Duration>,
    /// The final duration once it is not running; measured when `None`.
    pub duration: Option<Duration>,
    /// The live counter stays hidden this long (the placeholder shows). One second by default.
    pub show_after: Duration,
    /// Shown before `show_after`.
    pub placeholder: Option<String>,
    /// A tenth of a second under ten seconds for a finished step. On by default.
    pub precise: bool,
    /// Text before the time: "Thought for".
    pub prefix: Option<String>,
}

impl Default for StepTimerProps {
    fn default() -> Self {
        Self {
            running: false,
            started_at: None,
            duration: None,
            show_after: Duration::from_secs(1),
            placeholder: None,
            precise: true,
            prefix: None,
        }
    }
}

impl StepTimerProps {
    setters!(
        running: bool,
        started_at: Option<Duration>,
        duration: Option<Duration>,
        show_after: Duration,
        placeholder: Option<String>,
        precise: bool,
        prefix: Option<String>,
    );
}

/// The words a step timer shows: the live seconds (or the placeholder before `show_after`), the duration once
/// done, with the prefix.
fn label(p: &StepTimerProps, seconds: u64, took: Option<Duration>) -> String {
    let time = if p.running {
        if u128::from(seconds).saturating_mul(1000) < p.show_after.as_millis() || seconds == 0 {
            return p.placeholder.clone().unwrap_or_default();
        }
        live_seconds(seconds)
    } else {
        match p.duration.or(took) {
            Some(d) => format_step_duration(d, p.precise),
            None => return p.placeholder.clone().unwrap_or_default(),
        }
    };
    match &p.prefix {
        Some(prefix) => format!("{prefix} {time}"),
        None => time,
    }
}

/// `d` as ISO 8601: `PT12.4S`.
fn iso(d: Duration) -> String {
    format!("PT{}.{}S", d.as_secs(), d.subsec_millis() / 100)
}

/// A step timer showing `props` (a value, or a closure that reads the step).
#[must_use]
pub fn step_timer<M>(props: impl IntoValue<StepTimerProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let clock = use_step_clock(move || data.with(|p| p.running), move || data.with(|p| p.started_at));
        let words = Computed::new(move || {
            let (seconds, took) = (clock.seconds(), clock.took());
            data.with(|p| label(p, seconds, took))
        });
        div()
            .named("step-timer")
            .role(move || {
                if data.with(|p| p.running) {
                    Role::Timer
                } else {
                    Role::GenericContainer
                }
            })
            .aria_description(move || {
                let d = data.with(|p| {
                    if p.running {
                        Some(Duration::from_secs(clock.seconds()))
                    } else {
                        p.duration.or(clock.took())
                    }
                });
                d.map(iso).unwrap_or_default()
            })
            .tabular_nums(true)
            .nowrap(true)
            .text_color(move || c.get().fg_subtle)
            .child(text_bound(move || words.get()))
    })
}
