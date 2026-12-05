//! Cost explorer: two weeks of spend against the two before with a daily budget, then bands over 28 days in euros,
//! loading and empty.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::observability::{labelled, wobble};
use crate::gallery::{click_named, example, page_frame};
use crate::observability::{CostExplorerProps, CostRecord, CostVariant, cost_explorer};

const MODELS: [(&str, f64); 7] = [
    ("Claude Sonnet 5.5", 9.0),
    ("GPT-6.1 Sol", 4.0),
    ("Claude Haiku 5.5", 2.4),
    ("Llama 4 Maverick", 1.6),
    ("GPT-6.1 Astra", 1.1),
    ("Mistral Large 3", 0.6),
    ("Gemini 3 Flash", 0.5),
];
const USERS: [&str; 4] = ["ana@harbor.dev", "li@harbor.dev", "sam@harbor.dev", "kai@harbor.dev"];
const FEATURES: [&str; 3] = ["Support chat", "Ticket triage", "Search answers"];

/// `days` days of spend from day `from` (of October), `scale` times the usual.
pub(crate) fn records(seed: u32, from: u32, days: u32, scale: f64) -> Vec<CostRecord> {
    let mut out = Vec::new();
    for d in 0..days {
        let weekend = (from.saturating_add(d)) % 7 >= 5;
        for (k, (model, base)) in MODELS.iter().enumerate() {
            let i = u32::try_from(k).unwrap_or(0);
            let w = wobble(seed.wrapping_add(i), d);
            let cost = base * scale * (0.7 + w * 0.6) * if weekend { 0.4 } else { 1.0 };
            let user = k
                .checked_rem(USERS.len())
                .and_then(|i| USERS.get(i))
                .copied()
                .unwrap_or("ana@harbor.dev");
            let feature = k
                .checked_rem(FEATURES.len())
                .and_then(|i| FEATURES.get(i))
                .copied()
                .unwrap_or("Support chat");
            let day = crate::gallery::observability::day_after_aug_1(61_u32.saturating_add(from).saturating_add(d));
            let requests = u64::from(
                (d % 7)
                    .saturating_mul(13)
                    .saturating_add(i.saturating_mul(31))
                    .saturating_add(90),
            );
            let requests = requests.saturating_mul(if k == 0 { 9 } else { 4 });
            out.push(CostRecord::new(
                day,
                *model,
                user,
                feature,
                (cost * 100.0).round() / 100.0,
                requests,
            ));
        }
    }
    out
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let demo = cost_explorer(
            CostExplorerProps::new(records(1, 14, 14, 1.2))
                .previous_records(Some(records(2, 0, 14, 0.95)))
                .daily_budget(Some(25.0)),
        );
        page_frame(
            "Cost explorer",
            "Spend by model, user or feature over days, with its change and a breakdown table; rows light their group.",
            [
                example("Two weeks against the two before", div().width(820.0).child(demo)),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(24.0)
                        .width(820.0)
                        .child(labelled(
                            "Bands over 28 days, euros",
                            cost_explorer(
                                CostExplorerProps::new(records(3, 0, 28, 1.0))
                                    .variant(CostVariant::Area)
                                    .currency("EUR".to_owned())
                                    .max_series(3),
                            )
                            .default_dimension(crate::observability::CostDimension::Feature),
                        ))
                        .child(labelled(
                            "Loading",
                            cost_explorer(CostExplorerProps::default().loading(true).height(120.0)),
                        ))
                        .child(labelled(
                            "Empty",
                            cost_explorer(CostExplorerProps::default().height(120.0)),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Switch to users and light a row.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "cost-explorer-toggle")?;
    s.frame("a group lit")?;
    Ok(())
}
