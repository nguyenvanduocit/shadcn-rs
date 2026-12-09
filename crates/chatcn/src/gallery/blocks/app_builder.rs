//! App builder gallery example.
use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};
use std::rc::Rc;

use crate::blocks::{AppBuilderFile, AppBuilderProps, AppBuilderVersion, app_builder};
use crate::gallery::{click_named, example, page_frame};

/// Mount the block and its deterministic fixture.
pub fn render() -> Element {
    component(|| {
        let published = Signal::new(false);
        let revisions = vec![
            AppBuilderVersion {
                id: "v1".into(),
                summary: Some("Added the catalog".into()),
                files: vec![AppBuilderFile {
                    path: "src/catalog.rs".into(),
                    code: "fn catalog() { }".into(),
                    status: crate::code::FileStatus::Added,
                    churn: Some((1, 0)),
                }],
                ..Default::default()
            },
            AppBuilderVersion {
                id: "v2".into(),
                summary: Some("Added filters and availability".into()),
                url: Some("localhost:5173".into()),
                files: vec![AppBuilderFile {
                    path: "src/catalog.rs".into(),
                    code: "fn catalog() {\n    show_available();\n}".into(),
                    status: crate::code::FileStatus::Modified,
                    churn: Some((2, 1)),
                }],
                ..Default::default()
            },
        ];
        page_frame(
            "App builder",
            "Compare generated versions, open a device preview, or browse the source.",
            [example(
                "Interactive example",
                div()
                    .height(570.0)
                    .child(app_builder(
                        AppBuilderProps::default()
                            .title("Ceramics studio".to_owned())
                            .versions(Some(revisions))
                            .on_publish(move || published.set(true))
                            .preview(Some(Rc::new(|version, _| {
                                div()
                                    .padding(36.0)
                                    .child(gui::text("Ceramics studio").text_size(28.0))
                                    .child(gui::text(version.summary.unwrap_or_default()))
                                    .into_element()
                            }))),
                    ))
                    .child(gui::text_bound(move || {
                        if published.get() { "Published v2" } else { "" }.to_owned()
                    })),
            )],
        )
    })
    .into_element()
}

/// Capture the significant states of the demo.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "app-builder-publish")?;
    s.frame("published")?;
    Ok(())
}
