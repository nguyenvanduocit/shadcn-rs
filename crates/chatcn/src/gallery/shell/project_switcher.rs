//! Project switcher gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{ChatProject, ProjectSwitcherProps, project_switcher};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the project switcher example.
pub fn render() -> Element {
    page_frame(
        "Project switcher",
        "Choose a project to bring its files into the conversation.",
        [example(
            "Project switcher",
            project_switcher(ProjectSwitcherProps::default().projects(vec![ChatProject {
                id: "studio".into(),
                name: "Studio".into(),
                files_count: Some(4),
                ..Default::default()
            }])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "project-switcher-trigger")?;
    s.frame("interaction")?;
    Ok(())
}
