//! Gallery for knowledge-base.
use crate::gallery::{example, page_frame};
use crate::settings::{KnowledgeBaseProps, KnowledgeFile, KnowledgeFileStatus, knowledge_base};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    knowledge_base(KnowledgeBaseProps::default().files(vec![
            KnowledgeFile::default()
                .id("f1".into())
                .name("Roadmap.md".into())
                .status(KnowledgeFileStatus::Ready)
                .tokens(Some(1200)),
        ]))
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Knowledge-base", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
