//! Comparison table: Postgres hosts for staging, the best values marked and a choose button per column; and
//! reserved columns while options stream.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::generative_ui::{
    AttributeType, Better, ComparisonAttribute, ComparisonOption, ComparisonTableProps, comparison_table,
};

/// The hosts compared.
#[must_use]
pub fn hosts() -> (Vec<ComparisonOption>, Vec<ComparisonAttribute>) {
    let options = vec![
        ComparisonOption::new("neon", "Neon")
            .description(Some("Serverless Postgres".to_owned()))
            .recommended(true)
            .value("price", 19.0)
            .value("storage", 10.0)
            .value("branching", true)
            .value("region", "Frankfurt"),
        ComparisonOption::new("supabase", "Supabase")
            .description(Some("Postgres with auth".to_owned()))
            .value("price", 25.0)
            .value("storage", 8.0)
            .value("branching", true)
            .value("region", "Frankfurt"),
        ComparisonOption::new("rds", "RDS")
            .description(Some("Managed by AWS".to_owned()))
            .value("price", 31.0)
            .value("storage", 20.0)
            .value("branching", false)
            .value("region", "Ireland"),
    ];
    let attributes = vec![
        ComparisonAttribute::new("price", "Monthly price")
            .kind(AttributeType::Currency)
            .better(Some(Better::Lower)),
        ComparisonAttribute::new("storage", "Included storage")
            .kind(AttributeType::Number)
            .unit(Some("GB".to_owned()))
            .better(Some(Better::Higher)),
        ComparisonAttribute::new("branching", "Database branching").kind(AttributeType::Boolean),
        ComparisonAttribute::new("region", "Nearest region").hint(Some("To the staging cluster".to_owned())),
    ];
    (options, attributes)
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Comparison table",
        "Options side by side, the best value in each row marked, the recommended option tinted.",
        [
            example(
                "Option comparison",
                once::component(|| {
                    let chosen: Signal<Option<String>> = Signal::new(None);
                    comparison_table(move || {
                        let (o, a) = hosts();
                        ComparisonTableProps::new(o, a)
                            .title(Some("Postgres for the staging environment".to_owned()))
                            .selected_id(chosen.get())
                            .on_select(move |id| chosen.set(Some(id)))
                    })
                }),
            ),
            example("Loading and streaming", {
                let (o, a) = hosts();
                comparison_table(
                    ComparisonTableProps::new(o.into_iter().take(1).collect(), a)
                        .title(Some("Still comparing".to_owned()))
                        .streaming(true)
                        .expected_options(Some(3)),
                )
            }),
        ],
    )
    .into_element()
}

/// Chooses an option.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "comparison-table-choose")?;
    s.frame("chosen")?;
    Ok(())
}
