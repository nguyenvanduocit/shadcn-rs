//! Demonstration and state examples for sheet widget.

use crate::apps_sdk::{
    SheetWidgetColumn, SheetWidgetProps, SheetWidgetRow, WidgetLoadingProps, WidgetSkeletonsProps as PlaceholderProps,
    sheet_widget, widget_loading, widget_skeletons as placeholder,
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
            "Sheet widget",
            "",
            [
                example(
                    "Edit and submit cells",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            sheet_widget(
                                SheetWidgetProps::default()
                                    .columns(vec![
                                        SheetWidgetColumn::default().id("item".into()).header("Item".into()),
                                    ])
                                    .default_rows(vec![
                                        SheetWidgetRow::default()
                                            .id("first".into())
                                            .cells([("item".into(), "Train ticket".into())].into_iter().collect()),
                                    ]),
                            )
                        },
                    ),
                ),
                example(
                    "Restored edit against original values",
                    sheet_widget(
                        SheetWidgetProps::default()
                            .columns(vec![
                                SheetWidgetColumn::default().id("item".into()).header("Item".into()),
                            ])
                            .default_rows(vec![
                                SheetWidgetRow::default()
                                    .id("first".into())
                                    .cells([("item".into(), "Train ticket".into())].into_iter().collect()),
                            ])
                            .base_rows(Some(vec![
                                SheetWidgetRow::default()
                                    .id("first".into())
                                    .cells([("item".into(), "Bus ticket".into())].into_iter().collect()),
                            ]))
                            .on_submit(|_| {}),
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
    crate::gallery::click_named(s, "sheet-widget-cell")?;
    s.frame("interacted")?;
    Ok(())
}
