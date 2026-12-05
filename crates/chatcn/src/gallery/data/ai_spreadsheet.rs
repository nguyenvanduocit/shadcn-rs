//! AI spreadsheet gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{
    AiSheetCell, AiSpreadsheetProps, DataTableColumn, DataTableRow, SheetCellStatus, SheetColumn, SheetPrompt,
    ai_spreadsheet,
};
use crate::gallery::{example, page_frame};

/// Display generated and failed cells beside their source records.
pub fn render() -> Element {
    page_frame(
        "AI spreadsheet",
        "Run a prompt over a column of records.",
        [example(
            "Support requests",
            ai_spreadsheet(
                AiSpreadsheetProps::default()
                    .title("Support requests".into())
                    .columns(vec![
                        SheetColumn::new(DataTableColumn::new("subject", "Subject").width(215)),
                        SheetColumn::new(DataTableColumn::new("topic", "Suggested topic"))
                            .ai(Some(
                                SheetPrompt::default().prompt("Label the topic in one or two words.".into()),
                            ))
                            .progress(Some(crate::data::SheetProgress::default().done(1).failed(1))),
                    ])
                    .rows(vec![
                        DataTableRow::new(1, serde_json::json!({"subject":"Missing invoice"})),
                        DataTableRow::new(2, serde_json::json!({"subject":"Tracking never updated"})),
                    ])
                    .cells(std::collections::BTreeMap::from([(
                        "topic".into(),
                        [
                            (
                                1,
                                AiSheetCell::default()
                                    .status(SheetCellStatus::Done)
                                    .value(Some("Billing".into())),
                            ),
                            (
                                2,
                                AiSheetCell::default()
                                    .status(SheetCellStatus::Failed)
                                    .reason(Some("Rate limit".into())),
                            ),
                        ]
                        .into(),
                    )])),
            )
            .on_fill_column(|_, _, _| {}),
        )],
    )
    .into_element()
}

/// Capture both the completed and failed cell.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("cell-states")?;
    Ok(())
}
