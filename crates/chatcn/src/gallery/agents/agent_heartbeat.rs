//! Agent heartbeat: events arrive, then stop, and after 10 s of quiet the agent reads as stale; then every state of
//! the text and the trace.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::agents::{
    AgentHeartbeatProps, AgentHeartbeatTraceProps, HeartbeatEvent, HeartbeatKind, agent_heartbeat,
    agent_heartbeat_trace,
};
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Events every `every` ms from `from` to `to`, a tool call each `tool_every`.
fn burst(from: u64, to: u64, every: u64, tool_every: u64) -> Vec<HeartbeatEvent> {
    (from..to)
        .step_by(usize::try_from(every).unwrap_or(1).max(1))
        .map(|t| {
            let kind = if t.checked_rem(tool_every).is_some_and(|r| r < every) {
                HeartbeatKind::Tool
            } else {
                HeartbeatKind::Token
            };
            HeartbeatEvent::new(ms(t), kind)
        })
        .collect()
}

fn live() -> gui::Div {
    let events = Signal::new(Vec::<HeartbeatEvent>::new());
    for e in burst(0, 4_000, 150, 1_000) {
        let _ = gui::clock::after(e.at, move || events.update(|v| v.push(e)));
    }
    stack(480.0, 10.0)
        .child(agent_heartbeat_trace(move || {
            AgentHeartbeatTraceProps::new(events.get()).name(Some("Checkout fix".to_owned()))
        }))
        .child(agent_heartbeat(move || {
            AgentHeartbeatProps::new(events.with(|v| v.last().map(|e| e.at)))
        }))
}

fn states() -> gui::Div {
    // The page mounts at clock time 0; the samples sit in the past by giving times past their age at a later now.
    let ago = |secs: u64| Some(Duration::from_secs(60).saturating_sub(Duration::from_secs(secs)));
    let row = |a: gui::Div, b: gui::Div| div().display(Display::Flex).gap(48.0).child(a).child(b);
    let named = |p: AgentHeartbeatTraceProps| p.name(Some("Sample agent".to_owned()));
    stack(720.0, 20.0)
        .child(row(
            stack(320.0, 6.0)
                .child(agent_heartbeat(AgentHeartbeatProps::new(None)))
                .child(agent_heartbeat(AgentHeartbeatProps::new(ago(6))))
                .child(agent_heartbeat(AgentHeartbeatProps::new(ago(51)))),
            stack(320.0, 6.0)
                .child(agent_heartbeat(
                    AgentHeartbeatProps::new(ago(38)).stale_after(Duration::from_secs(60)),
                ))
                .child(agent_heartbeat(AgentHeartbeatProps::new(ago(0)).frozen(true))),
        ))
        .child(row(
            stack(320.0, 6.0).child(agent_heartbeat_trace(named(AgentHeartbeatTraceProps::new(burst(
                35_000, 60_000, 400, 4_000,
            ))))),
            stack(320.0, 6.0).child(agent_heartbeat_trace(named(AgentHeartbeatTraceProps::new(
                [36_000, 44_000, 51_000, 58_000]
                    .into_iter()
                    .map(|t| HeartbeatEvent::new(ms(t), HeartbeatKind::Log))
                    .collect(),
            )))),
        ))
        .child(row(
            stack(320.0, 6.0).child(agent_heartbeat_trace(named(AgentHeartbeatTraceProps::new(burst(
                30_000, 41_000, 400, 4_000,
            ))))),
            stack(320.0, 6.0).child(agent_heartbeat_trace(named(AgentHeartbeatTraceProps::new({
                let mut v = burst(31_000, 52_000, 700, 0);
                v.push(HeartbeatEvent::new(ms(46_000), HeartbeatKind::Error));
                v
            })))),
        ))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Agent heartbeat",
            "Last activity that ticks once a second, and a live trace of every event.",
            [example("Agent heartbeat", live()), example("States", states())],
        )
    })
    .into_element()
}

/// Busy, then quiet, then stale.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(Duration::from_secs(2));
    s.frame("busy")?;
    s.wait(Duration::from_secs(5));
    s.frame("slowing")?;
    s.wait(Duration::from_secs(8));
    s.frame("stale")?;
    s.wait(Duration::from_secs(46));
    s.frame("states at a minute")?;
    Ok(())
}
