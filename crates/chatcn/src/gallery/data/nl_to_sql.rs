//! Question-to-SQL gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{NlToSqlProps, NlToSqlTable, nl_to_sql};
use crate::gallery::{click_named, example, page_frame};

/// Show an editable query and the source schema.
pub fn render() -> Element {
    page_frame(
        "Question to SQL",
        "Review a suggested query and inspect its schema.",
        [example(
            "Late shipments",
            nl_to_sql(
                NlToSqlProps::default()
                    .question("How many shipments were late?".into())
                    .tables(vec![NlToSqlTable::new("shipments").columns(vec![
                        ("arrived_at".into(), "timestamp".into()),
                        ("promised_at".into(), "timestamp".into()),
                    ])]),
            )
            .default_sql("SELECT count(*) FROM shipments WHERE arrived_at > promised_at")
            .on_run(|_| {}),
        )],
    )
    .into_element()
}

/// Inspect the table schema.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    click_named(s, "nl-to-sql-table")?;
    s.frame("schema")?;
    Ok(())
}
