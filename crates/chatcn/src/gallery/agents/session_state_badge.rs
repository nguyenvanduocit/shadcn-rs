//! Session state badge: a fleet of agents with rings, badges, a summary bar and one session's history; then
//! every state as a badge, an outline, a glyph, a ring and plain, and a live change.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text};

use crate::agents::{
    SessionSpan, SessionState, SessionStateBadgeProps, SessionStateRingProps, SessionStateSize,
    SessionStateSummaryProps, SessionStateTimelineProps, SessionStateVariant, session_state_badge, session_state_ring,
    session_state_summary, session_state_timeline,
};
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

fn min(m: u64) -> Duration {
    Duration::from_secs(m.saturating_mul(60))
}

fn fleet() -> gui::Div {
    let c = use_chatcn();
    let agents = [
        (
            "RN",
            "Release notes",
            "Drafting the 4.2 notes from 44 merged PRs",
            SessionState::Active,
        ),
        (
            "MG",
            "Migration 0042",
            "Dry run of the orders table on staging",
            SessionState::Error,
        ),
        (
            "FT",
            "Flaky tests",
            "Stabilizing the onboarding browser test",
            SessionState::Active,
        ),
        (
            "DS",
            "Docs sweep",
            "Updating every install snippet to the CLI",
            SessionState::Complete,
        ),
        (
            "IA",
            "Icon audit",
            "Listing icons the app uses that the set lacks",
            SessionState::Active,
        ),
    ];
    let rows = agents.into_iter().map(move |(ini, name, task, state)| {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(12.0)
            .padding_x(20.0)
            .padding_y(10.0)
            .border_top(1.0)
            .border_color(move || c.get().border)
            .child(session_state_ring(
                SessionStateRingProps::new(state, ini).name(Some(name.to_owned())),
            ))
            .child(
                div()
                    .flex_grow(1.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(text(name).font_weight(500).text_size(13.0))
                    .child(text(task).text_size(12.0).text_color(move || c.get().fg_subtle)),
            )
            .child(session_state_badge(
                SessionStateBadgeProps::new(state)
                    .variant(SessionStateVariant::Outline)
                    .announce(false),
            ))
    });
    div()
        .width(576.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().card)
        .child(
            div().padding(20.0).child(session_state_summary(
                SessionStateSummaryProps::new(vec![
                    (SessionState::Active, 3),
                    (SessionState::Error, 1),
                    (SessionState::Complete, 1),
                ])
                .title(Some("Agents".to_owned()))
                .description(Some("billing-api, this morning".to_owned())),
            )),
        )
        .children(rows)
        .child(
            div()
                .padding(20.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(session_state_timeline(
                    SessionStateTimelineProps::new(vec![
                        SessionSpan::new(SessionState::Pending, Duration::ZERO, Some(Duration::from_secs(20))),
                        SessionSpan::new(SessionState::Active, Duration::from_secs(20), Some(min(2))),
                        SessionSpan::new(SessionState::AwaitingInput, min(2), Some(min(5))),
                        SessionSpan::new(SessionState::Active, min(5), None),
                    ])
                    .now(Some(min(6)))
                    .title(Some("Release notes, this session".to_owned())),
                )),
        )
}

fn row(variant: SessionStateVariant, size: SessionStateSize) -> gui::Div {
    div()
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(8.0)
        .children(SessionState::ALL.into_iter().map(move |s| {
            session_state_badge(
                SessionStateBadgeProps::new(s)
                    .variant(variant)
                    .size(size)
                    .announce(false),
            )
        }))
}

fn states() -> gui::Div {
    let live = Signal::new(SessionState::Active);
    let _wait = gui::clock::after(Duration::from_secs(2), move || live.set(SessionState::AwaitingInput));
    let _done = gui::clock::after(Duration::from_secs(4), move || live.set(SessionState::Complete));
    let rings = div().display(Display::Flex).gap(16.0).children(
        SessionState::ALL
            .into_iter()
            .zip(["IA", "RN", "MG", "QA", "DS", "TR"])
            .map(|(s, ini)| {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(session_state_ring(
                        SessionStateRingProps::new(s, ini).size(SessionStateSize::Lg),
                    ))
                    .child(session_state_badge(
                        SessionStateBadgeProps::new(s)
                            .variant(SessionStateVariant::Plain)
                            .announce(false),
                    ))
            }),
    );
    stack(640.0, 20.0)
        .child(row(SessionStateVariant::Badge, SessionStateSize::Md))
        .child(row(SessionStateVariant::Outline, SessionStateSize::Sm))
        .child(row(SessionStateVariant::Icon, SessionStateSize::Md))
        .child(rings)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Between)
                .child(text("Release notes"))
                .child(session_state_badge(
                    SessionStateBadgeProps::new(SessionState::AwaitingInput)
                        .variant(SessionStateVariant::Plain)
                        .label(Some("Needs approval".to_owned())),
                )),
        )
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(12.0)
                .child(session_state_ring(move || {
                    SessionStateRingProps::new(live.get(), "RN").name(Some("Release agent".to_owned()))
                }))
                .child(session_state_badge(move || SessionStateBadgeProps::new(live.get()))),
        )
        .child(session_state_summary(
            SessionStateSummaryProps::new(vec![
                (SessionState::Active, 4),
                (SessionState::AwaitingInput, 1),
                (SessionState::Error, 1),
                (SessionState::Complete, 9),
                (SessionState::Pending, 2),
            ])
            .title(Some("Agents".to_owned())),
        ))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Session state badge",
            "The six agent session states as a badge, a ring around an avatar, a fleet summary and a session history.",
            [example("Session state badge", fleet()), example("States", states())],
        )
    })
    .into_element()
}

/// The live session waits for you, then finishes.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("working")?;
    s.wait(Duration::from_millis(2_200));
    s.frame("needs you")?;
    s.wait(Duration::from_secs(2));
    s.frame("done")?;
    Ok(())
}
