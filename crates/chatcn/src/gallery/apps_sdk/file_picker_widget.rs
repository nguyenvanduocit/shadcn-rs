//! Demonstration and state examples for file picker widget.

use crate::apps_sdk::{
    FilePickerWidgetEntry, FilePickerWidgetKind, FilePickerWidgetProps, WidgetLoadingProps,
    WidgetSkeletonsProps as PlaceholderProps, file_picker_widget, widget_loading, widget_skeletons as placeholder,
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
            "File picker widget",
            "",
            [
                example(
                    "Choose files to attach",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            file_picker_widget(
                                FilePickerWidgetProps::default()
                                    .entries(vec![
                                        FilePickerWidgetEntry::default()
                                            .id("notes".into())
                                            .name("Meeting notes".into())
                                            .kind(FilePickerWidgetKind::Document),
                                    ])
                                    .on_attach(|_| {}),
                            )
                        },
                    ),
                ),
                example(
                    "Connecting to the drive",
                    file_picker_widget(
                        FilePickerWidgetProps::default()
                            .entries(vec![
                                FilePickerWidgetEntry::default()
                                    .id("notes".into())
                                    .name("Meeting notes".into())
                                    .kind(FilePickerWidgetKind::Document),
                            ])
                            .on_attach(|_| {})
                            .loading(true),
                    ),
                ),
                example(
                    "Unsupported file",
                    file_picker_widget(
                        FilePickerWidgetProps::default()
                            .entries(vec![
                                FilePickerWidgetEntry::default()
                                    .id("notes".into())
                                    .name("Meeting notes".into())
                                    .kind(FilePickerWidgetKind::Document),
                            ])
                            .on_attach(|_| {})
                            .accept(vec![FilePickerWidgetKind::Pdf]),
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
    crate::gallery::click_named(s, "file-picker-widget-entry")?;
    s.frame("interacted")?;
    Ok(())
}
