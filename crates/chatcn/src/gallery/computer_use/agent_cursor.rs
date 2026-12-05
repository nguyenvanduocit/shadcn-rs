//! The agent's cursor over a recorded run, a click-to-move box and its states.

use std::time::Duration;

use gui::clock;
use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal, div};

use super::{labelled, screen_box, shop_page};
use crate::computer_use::{ActionKind, AgentCursorProps, CursorAction, CursorState, agent_cursor};
use crate::gallery::{click_named, example, page_frame};

/// The recorded run: where the cursor goes and what it does there.
fn run() -> Vec<(f32, f32, CursorAction)> {
    vec![
        (
            0.45,
            0.08,
            CursorAction::new(ActionKind::Click, "Click Search").id("s1"),
        ),
        (
            0.45,
            0.08,
            CursorAction::new(ActionKind::Type, "Type ridge runner").id("s2"),
        ),
        (
            0.82,
            0.38,
            CursorAction::new(ActionKind::Click, "Click size 10.5").id("s3"),
        ),
        (
            0.66,
            0.52,
            CursorAction::new(ActionKind::Click, "Click Add to cart").id("s4"),
        ),
        (0.93, 0.08, CursorAction::new(ActionKind::Click, "Click Cart").id("s5")),
    ]
}

/// The run, the playground and the states.
pub fn render() -> Element {
    component(|| {
        let step = Signal::new(0_usize);
        for i in 1..run().len() {
            let at = u64::try_from(i).unwrap_or(0).saturating_mul(1_200);
            clock::after(Duration::from_millis(at), move || step.set(i));
        }
        let target = Signal::new((0.3_f32, 0.4_f32));
        page_frame(
            "Agent cursor",
            "The agent's pointer over a screen, naming each action and ringing each click.",
            [
                example(
                    "A recorded run",
                    screen_box(560.0).child(shop_page()).child(agent_cursor(move || {
                        let steps = run();
                        let (x, y, action) =
                            steps
                                .get(step.get())
                                .cloned()
                                .unwrap_or((0.5, 0.5, CursorAction::default()));
                        AgentCursorProps::default()
                            .at(x, y)
                            .action(Some(action))
                            .name(Some("Agent".to_owned()))
                    })),
                ),
                example(
                    "Click to move",
                    screen_box(560.0)
                        .named("agent-cursor-playground")
                        .on_click(move |e| {
                            let (w, h) = (e.bounds.width.max(1.0), e.bounds.height.max(1.0));
                            target.set(((e.x - e.bounds.x) / w, (e.y - e.bounds.y) / h));
                        })
                        .child(shop_page())
                        .child(agent_cursor(move || {
                            let (x, y) = target.get();
                            AgentCursorProps::default().at(x, y).action(Some(
                                CursorAction::new(ActionKind::Click, "Click here").id(format!("{x}-{y}")),
                            ))
                        })),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Grid)
                        .grid_columns(gui::Tracks::repeat(2, gui::Track::Fr(1.0)))
                        .gap(16.0)
                        .child(labelled(
                            "Active",
                            screen_box(270.0).child(shop_page()).child(agent_cursor(
                                AgentCursorProps::default()
                                    .at(0.66, 0.52)
                                    .action(Some(CursorAction::new(ActionKind::Click, "Click Add to cart"))),
                            )),
                        ))
                        .child(labelled(
                            "Typing",
                            screen_box(270.0).child(shop_page()).child(agent_cursor(
                                AgentCursorProps::default()
                                    .at(0.45, 0.08)
                                    .name(Some("Agent".to_owned()))
                                    .action(Some(CursorAction::new(ActionKind::Type, "Type ridge runner"))),
                            )),
                        ))
                        .child(labelled(
                            "Idle",
                            screen_box(270.0).child(shop_page()).child(agent_cursor(
                                AgentCursorProps::default()
                                    .at(0.5, 0.6)
                                    .state(CursorState::Idle)
                                    .idle_label(Some("Waiting for your approval".to_owned())),
                            )),
                        ))
                        .child(labelled(
                            "Near the edge",
                            screen_box(270.0).child(shop_page()).child(agent_cursor(
                                AgentCursorProps::default()
                                    .at(0.93, 0.08)
                                    .action(Some(CursorAction::new(ActionKind::Click, "Click Cart"))),
                            )),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Play the run and move the playground's cursor.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(2_500));
    s.frame("mid run")?;
    click_named(s, "agent-cursor-playground")?;
    s.wait(Duration::from_millis(800));
    s.frame("moved")?;
    Ok(())
}
