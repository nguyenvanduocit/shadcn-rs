//! Demonstration and state examples for checklist widget.

use crate::apps_sdk::{
    ChecklistWidgetItem, ChecklistWidgetProps, WidgetLoadingProps, WidgetSkeletonsProps as PlaceholderProps,
    checklist_widget, widget_loading, widget_skeletons as placeholder,
};
use crate::gallery::{example, page_frame};
use crate::{ChatcnStream, script as run};
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Show sample data and alternate states.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(
            run()
                .assistant()
                .wait(Duration::from_millis(320))
                .text("Widget ready")
                .build(),
        );
        page_frame(
            "Checklist widget",
            "",
            [
                example(
                    "Complete and reorder steps",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            checklist_widget(
                                ChecklistWidgetProps::default()
                                    .default_items(vec![
                                        ChecklistWidgetItem::default()
                                            .id("keys".into())
                                            .label("Collect keys".into()),
                                    ])
                                    .addable(true),
                            )
                        },
                    ),
                ),
                example(
                    "Fixed sequence, complete",
                    checklist_widget(
                        ChecklistWidgetProps::default()
                            .default_items(vec![
                                ChecklistWidgetItem::default()
                                    .id("keys".into())
                                    .label("Collect keys".into()),
                            ])
                            .addable(true)
                            .default_items(vec![
                                ChecklistWidgetItem::default()
                                    .id("keys".into())
                                    .label("Collect keys".into())
                                    .done(true),
                            ])
                            .reorderable(false)
                            .addable(false),
                    ),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the placeholder, the widget, and its primary action.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("waiting")?;
    s.wait(Duration::from_millis(720));
    s.frame("ready")?;
    crate::gallery::click_named(s, "checklist-widget-item")?;
    s.frame("interacted")?;
    Ok(())
}
