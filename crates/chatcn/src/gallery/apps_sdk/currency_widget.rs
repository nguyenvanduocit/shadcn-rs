//! Demonstration and state examples for currency widget.

use crate::apps_sdk::{
    CurrencyWidgetProps, WidgetLoadingProps, WidgetSkeletonsProps as PlaceholderProps, currency_widget, widget_loading,
    widget_skeletons as placeholder,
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
            "Currency widget",
            "",
            [
                example(
                    "Convert an amount",
                    widget_loading(
                        move || WidgetLoadingProps::default().loading(stream.status().is_busy()),
                        || placeholder(PlaceholderProps::default().pulse(false)),
                        || {
                            currency_widget(
                                CurrencyWidgetProps::default()
                                    .rates([("USD".into(), 1.0), ("EUR".into(), 0.9)].into_iter().collect()),
                            )
                        },
                    ),
                ),
                example(
                    "Rates delayed and fee applied",
                    currency_widget(
                        CurrencyWidgetProps::default()
                            .rates([("USD".into(), 1.0), ("EUR".into(), 0.9)].into_iter().collect())
                            .updated_at(Some(std::time::SystemTime::UNIX_EPOCH))
                            .history(vec![0.93, 0.91, 0.9])
                            .fee(Some(0.0175)),
                    ),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the first response and its handoff.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("waiting")?;
    s.wait(Duration::from_millis(720));
    s.frame("ready")?;
    Ok(())
}
