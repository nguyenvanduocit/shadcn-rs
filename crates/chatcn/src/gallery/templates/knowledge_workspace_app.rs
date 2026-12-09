//! Knowledge Workspace App gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::templates::{
    KnowledgeWorkspaceAppProps, KwAnswer, KwCitation, KwSource, KwTurn, TemplateLayout, knowledge_workspace_app,
};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Build the interactive gallery example.
pub fn render() -> Element {
    page_frame(
        "Knowledge Workspace App",
        "Ask selected sources, inspect cited evidence, and use the same notebook for study.",
        [example(
            "Knowledge Workspace App",
            knowledge_workspace_app(
                KnowledgeWorkspaceAppProps::default()
                    .notebook("Sleep and learning".into())
                    .sources(vec![
                        KwSource::default()
                            .source(crate::knowledge::NotebookSource::new("notes", "Lecture notes"))
                            .document(Some(crate::knowledge::PdfDocument::new(
                                "Lecture notes",
                                vec![crate::knowledge::PdfPage::new(
                                    1,
                                    vec![crate::knowledge::PdfBlock::new("Sleep supports consolidation.")],
                                )],
                            ))),
                    ])
                    .thread(vec![
                        KwTurn::default()
                            .id("first".into())
                            .question("What supports consolidation?".into())
                            .answer(
                                KwAnswer::default()
                                    .markdown("Sleep supports consolidation.".into())
                                    .citations(vec![
                                        KwCitation::default().id("1".into()).source_id("notes".into()).span(
                                            crate::knowledge::PdfSpan::quote(
                                                "sleep",
                                                1,
                                                "Sleep supports consolidation.",
                                            ),
                                        ),
                                    ]),
                            ),
                    ])
                    .layout(TemplateLayout::Desktop),
            ),
        )],
    )
    .into_element()
}

/// Exercise the gallery example in a scenario.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("notebook")?;
    click_named(s, "knowledge-workspace-citation")?;
    s.frame("passage")?;
    Ok(())
}
