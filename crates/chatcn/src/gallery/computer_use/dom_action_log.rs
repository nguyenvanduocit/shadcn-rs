//! A run's clicks and typing as a log, with the filmstrip, and the log's states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal, div};

use super::action_filmstrip::shop_run;
use super::labelled;
use crate::computer_use::{
    ActionFilmstripProps, ActionKind, DomAction, DomActionLogProps, DomRole, DomStatus, DomTarget, action_filmstrip,
    dom_action_log,
};
use crate::gallery::{click_named, example, page_frame};

fn act(id: &str, kind: ActionKind, target: &str, role: DomRole, at_s: u64) -> DomAction {
    DomAction {
        at_ms: Some(at_s.saturating_mul(1000)),
        selector: Some(format!("[aria-label=\"{target}\"]")),
        ..DomAction::new(id, kind, Some(DomTarget::new(target, role)))
    }
}

fn log() -> Vec<DomAction> {
    vec![
        DomAction {
            at_ms: Some(0),
            ..DomAction::navigate("n1", "https://northtrail.example/")
        },
        DomAction {
            frame: Some(1),
            ..act("a1", ActionKind::Click, "Search", DomRole::Field, 2)
        },
        DomAction {
            value: Some("ridge runner".to_owned()),
            frame: Some(2),
            ..act("a2", ActionKind::Type, "Search", DomRole::Field, 3)
        },
        DomAction {
            frame: Some(3),
            ..act("a3", ActionKind::Key, "Enter", DomRole::Key, 5)
        },
        DomAction {
            frame: Some(4),
            ..act("a4", ActionKind::Click, "Ridge Runner 2", DomRole::Link, 8)
        },
        DomAction {
            value: Some("10.5".to_owned()),
            frame: Some(5),
            ..act("a5", ActionKind::Select, "Size (US)", DomRole::Text, 12)
        },
        DomAction {
            frame: Some(6),
            ..act("a6", ActionKind::Click, "Add to cart", DomRole::Button, 15)
        },
        DomAction {
            at_ms: Some(60_000),
            ..DomAction::navigate("n2", "https://app.ledgerly.example/login")
        },
        DomAction {
            value: Some("ada@northfield.example".to_owned()),
            ..act("b1", ActionKind::Type, "Work email", DomRole::Field, 62)
        },
        DomAction {
            status: DomStatus::Skipped,
            ..act("b2", ActionKind::Click, "Password", DomRole::Field, 63)
        },
        DomAction {
            value: Some("Wellness stipend".to_owned()),
            status: DomStatus::Failed,
            error: Some("No option named \"Wellness stipend\". The list has \"Wellness\" and \"Health\".".to_owned()),
            ..act("b3", ActionKind::Select, "Category", DomRole::Select, 69)
        },
        DomAction {
            value: Some("Wellness".to_owned()),
            ..act("b4", ActionKind::Select, "Category", DomRole::Select, 72)
        },
    ]
}

/// The demo, with the filmstrip, and the states.
pub fn render() -> Element {
    component(|| {
        let index = Signal::new(6_usize);
        let mut streaming = log();
        streaming.truncate(4);
        if let Some(last) = streaming.last_mut() {
            last.status = DomStatus::Running;
        }
        page_frame(
            "DOM action log",
            "A readable log of what the agent clicked and typed, with selectors on demand.",
            [
                example(
                    "Two sites, a skipped step and a failed select",
                    div()
                        .max_width(Length::Px(680.0))
                        .child(dom_action_log(DomActionLogProps::default().actions(log()))),
                ),
                example(
                    "With the filmstrip",
                    div()
                        .display(Display::Grid)
                        .grid_columns(gui::Tracks::repeat(2, gui::Track::Fr(1.0)))
                        .gap(16.0)
                        .child(action_filmstrip(ActionFilmstripProps::default().steps(shop_run())).index_model(index))
                        .child(dom_action_log(move || {
                            let lit = index.get();
                            let actions = log();
                            let active = actions.iter().find(|a| a.frame == Some(lit)).map(|a| a.id.clone());
                            DomActionLogProps::default()
                                .actions(actions)
                                .active_id(active)
                                .max_height(Some(360.0))
                                .on_open_frame(move |frame, _| index.set(frame))
                        })),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .max_width(Length::Px(680.0))
                        .child(labelled(
                            "Streaming, with selectors",
                            dom_action_log(DomActionLogProps::default().actions(streaming))
                                .default_show_selectors(true),
                        ))
                        .child(labelled(
                            "Waiting for the first action",
                            dom_action_log(DomActionLogProps::default().loading(true)),
                        ))
                        .child(labelled("Empty", dom_action_log(DomActionLogProps::default()))),
                ),
            ],
        )
    })
    .into_element()
}

/// Turn selectors on.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "dom-action-log-selectors")?;
    s.frame("selectors")?;
    Ok(())
}
