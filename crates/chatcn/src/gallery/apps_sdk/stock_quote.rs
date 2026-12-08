//! Stock quote gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Stock quote",
            "Read a range and set a price alert.",
            [
                example(
                    "Interactive widget",
                    stock_quote(
                        StockQuoteProps::default()
                            .symbol("NORTH".to_owned())
                            .name("Northline Works".to_owned())
                            .exchange("Oslo".to_owned())
                            .price(Some(128.75))
                            .previous_close(Some(126.3))
                            .series(std::collections::BTreeMap::from([(
                                "1D".to_owned(),
                                vec![
                                    StockPoint { t: 1, v: 126.3 },
                                    StockPoint { t: 2, v: 127.5 },
                                    StockPoint { t: 3, v: 128.75 },
                                ],
                            )])),
                    ),
                ),
                example(
                    "Alternate state",
                    stock_quote(
                        StockQuoteProps::default()
                            .status(AppWidgetStatus::Error)
                            .on_retry(|()| {}),
                    ),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "stock-alert")?;
    s.frame("changed")?;

    Ok(())
}
