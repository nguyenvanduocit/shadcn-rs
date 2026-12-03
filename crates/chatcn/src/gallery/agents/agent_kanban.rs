//! Agent kanban: four columns of issues, agents on some, cards moving by drag or by their menu; then an empty
//! board and a read-only one.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::agents::{AgentKanbanProps, KanbanAgent, KanbanColumn, KanbanIssue, SessionState, agent_kanban};
use crate::gallery::agents::samples::stack;
use crate::gallery::{click_named, example, page_frame};

/// To do, In progress, In review, Done.
pub fn columns() -> Vec<KanbanColumn> {
    vec![
        KanbanColumn::new("todo", "To do"),
        KanbanColumn::new("doing", "In progress"),
        KanbanColumn::new("review", "In review"),
        KanbanColumn::new("done", "Done"),
    ]
}

/// Five issues across the board.
pub fn issues() -> Vec<KanbanIssue> {
    vec![
        KanbanIssue::new(
            "145",
            "ENG-145",
            "Orders table migration for split shipments",
            "todo",
            "Ravi Nair",
        ),
        KanbanIssue::new(
            "142",
            "ENG-142",
            "Checkout p95 regressed after the 14:05 deploy",
            "doing",
            "Ines Moreau",
        )
        .agent(Some(
            KanbanAgent::new("Checkout fix", SessionState::Active).activity(Some("Profiling createIntent".to_owned())),
        )),
        KanbanIssue::new(
            "139",
            "ENG-139",
            "Stabilize the onboarding tour browser test",
            "doing",
            "Tomas Lind",
        )
        .agent(Some(
            KanbanAgent::new("Flaky tests", SessionState::AwaitingInput)
                .activity(Some("Wants to skip a test on Safari".to_owned())),
        )),
        KanbanIssue::new(
            "131",
            "ENG-131",
            "Update install snippets to the new CLI flag",
            "review",
            "Ines Moreau",
        )
        .agent(Some(KanbanAgent::new("Docs sweep", SessionState::Complete)))
        .pr(Some("#431".to_owned())),
        KanbanIssue::new("120", "ENG-120", "Release notes, week 43", "done", "Tomas Lind")
            .agent(Some(KanbanAgent::new("Release notes", SessionState::Complete)))
            .pr(Some("#402".to_owned())),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let list = Signal::new(issues());
        let live = stack(1200.0, 0.0).child(agent_kanban(move || {
            AgentKanbanProps::new(columns(), list.get()).on_move(move |id, to| {
                list.update(|v| {
                    if let Some(i) = v.iter_mut().find(|i| i.id == id) {
                        i.column = to;
                    }
                });
            })
        }));
        let states = stack(1200.0, 32.0)
            .child(agent_kanban(AgentKanbanProps::new(
                columns().into_iter().take(3).collect(),
                Vec::new(),
            )))
            .child(agent_kanban(AgentKanbanProps::new(
                columns().into_iter().skip(1).take(2).collect(),
                issues()
                    .into_iter()
                    .filter(|i| i.column == "doing" || i.column == "review")
                    .collect(),
            )));
        page_frame(
            "Agent kanban",
            "Issues on a board with the agents working them; cards move by drag or by their menu.",
            [example("Agent kanban", live), example("States", states)],
        )
    })
    .into_element()
}

/// Open a card's move menu.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "agent-kanban-move")?;
    s.frame("menu")?;
    Ok(())
}
