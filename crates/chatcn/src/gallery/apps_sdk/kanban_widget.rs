//! Kanban widget gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Kanban widget",
            "Move an item through the workflow.",
            [
                example(
                    "Interactive widget",
                    kanban_widget(
                        KanbanWidgetProps::default()
                            .title("Studio launch".to_owned())
                            .columns(vec![
                                KanbanColumn {
                                    id: "todo".to_owned(),
                                    title: "To do".to_owned(),
                                    limit: Some(3),
                                },
                                KanbanColumn {
                                    id: "done".to_owned(),
                                    title: "Done".to_owned(),
                                    limit: None,
                                },
                            ])
                            .tasks(gui::Bind::default_value(vec![KanbanTask {
                                id: "launch".to_owned(),
                                title: "Prepare screenshots".to_owned(),
                                column: "todo".to_owned(),
                                assignee: "Sam".to_owned(),
                                ..Default::default()
                            }])),
                    ),
                ),
                example(
                    "Alternate state",
                    kanban_widget(KanbanWidgetProps::default().status(AppWidgetStatus::Loading)),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "kanban-advance")?;
    s.frame("changed")?;

    Ok(())
}
