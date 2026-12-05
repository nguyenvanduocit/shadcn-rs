//! Notebook sources gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{
    NotebookSource, NotebookSourceKind, NotebookSourceStatus, NotebookSourcesProps, notebook_sources,
};

fn sources() -> Vec<NotebookSource> {
    vec![
        NotebookSource::new("deck", "Quarterly planning deck.pdf").meta(Some("18 pages".into())),
        NotebookSource::new("post", "Release notes for the spring update")
            .kind(NotebookSourceKind::Web)
            .meta(Some("2,310 words".into())),
        NotebookSource::new("calls", "Support call notes, week 12").meta(Some("9 pages".into())),
        NotebookSource::new("talk", "Team meeting recording")
            .kind(NotebookSourceKind::Video)
            .status(NotebookSourceStatus::Processing),
        NotebookSource::new("csv", "Usage export.csv")
            .kind(NotebookSourceKind::Data)
            .status(NotebookSourceStatus::Failed)
            .error(Some(
                "The file is larger than 50 MB. Split it or export fewer columns.".into(),
            )),
    ]
}

/// Choose which sources a notebook chat answers from.
pub fn render() -> Element {
    page_frame(
        "Notebook sources",
        "Choose which sources the chat answers from.",
        [
            example(
                "Sources",
                notebook_sources(NotebookSourcesProps::default().sources(sources()))
                    .default_selected(vec!["deck".into(), "post".into()])
                    .on_add(|| {}),
            ),
            example(
                "No sources yet",
                notebook_sources(NotebookSourcesProps::default()).on_add(|| {}),
            ),
        ],
    )
    .into_element()
}

/// Select every ready source.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "notebook-sources-all")?;
    s.frame("all")?;
    Ok(())
}
