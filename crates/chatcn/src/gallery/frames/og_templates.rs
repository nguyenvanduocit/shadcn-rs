//! Open graph templates gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

/// Render the three template families.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let docs = og_docs(
            OgDocsProps::default()
                .title("Release guide".into())
                .description("Migrate the application one route at a time.".into())
                .section(vec!["Docs".into(), "Upgrade".into()])
                .badge("Guide".into()),
        );
        let model = og_model(
            OgModelProps::default()
                .name("Juniper".into())
                .maker("Field Research".into())
                .specs(vec![OgModelSpec {
                    label: "Context".into(),
                    value: "128".into(),
                    unit: Some("k".into()),
                }])
                .modalities(vec!["Text".into(), "Image".into()]),
        );
        let changes = og_changelog(
            OgChangelogProps::default()
                .version("2.8".into())
                .date("29 October 2026".into())
                .changes(vec![OgChange {
                    kind: OgChangeKind::Fixed,
                    text: "Preserve unread counts when sorting".into(),
                }]),
        );
        page_frame(
            "Open graph templates",
            "",
            [
                example(
                    "Documentation",
                    og_template_preview(OgTemplatePreviewProps::default().alt("Release guide".into()), docs),
                ),
                example(
                    "Model",
                    og_template_preview(OgTemplatePreviewProps::default().alt("Juniper model".into()), model),
                ),
                example(
                    "Changelog",
                    og_template_preview(OgTemplatePreviewProps::default().alt("Version 2.8".into()), changes),
                ),
            ],
        )
    })
    .into_element()
}
/// Capture the still templates.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("templates")?;
    Ok(())
}
