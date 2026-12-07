//! Spec compare: three packs on their specs, only differences, and the states.

use std::collections::BTreeMap;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{Better, CompareProduct, Spec, SpecCompareProps, SpecValue, spec_compare};
use crate::gallery::content::picture;
use crate::gallery::{click_named, example, page_frame};

fn vals(v: [(&str, SpecValue); 3]) -> BTreeMap<String, SpecValue> {
    v.into_iter().map(|(k, x)| (k.to_owned(), x)).collect()
}

/// Three packs and their specs.
#[must_use]
pub fn packs() -> SpecCompareProps {
    use SpecValue::{Bool, Number, Text};
    SpecCompareProps::new(
        vec![
            CompareProduct::new("tarn", "Tarn 22 L", 138.0).image(picture(56, 56, [200, 210, 220], [30, 36, 52])),
            CompareProduct::new("cairn", "Cairn 20 L", 149.0).image(picture(56, 56, [210, 190, 160], [60, 40, 30])),
            CompareProduct::new("fell", "Fell 24 L", 119.0).image(picture(56, 56, [180, 200, 180], [30, 50, 40])),
        ],
        vec![
            Spec::new(
                "wt",
                "Weight",
                vals([
                    ("tarn", Number(840.0)),
                    ("cairn", Number(690.0)),
                    ("fell", Number(910.0)),
                ]),
            )
            .better(Some(Better::Lower))
            .unit(Some("g".to_owned())),
            Spec::new(
                "water",
                "Waterproof",
                vals([("tarn", Bool(true)), ("cairn", Bool(true)), ("fell", Bool(true))]),
            ),
            Spec::new(
                "laptop",
                "Laptop sleeve",
                vals([
                    ("tarn", Text("16 in".to_owned())),
                    ("cairn", Text("14 in".to_owned())),
                    ("fell", Text("16 in".to_owned())),
                ]),
            ),
            Spec::new(
                "vol",
                "Volume",
                vals([("tarn", Number(22.0)), ("cairn", Number(20.0)), ("fell", Number(24.0))]),
            )
            .better(Some(Better::Higher))
            .unit(Some("L".to_owned())),
            Spec::new(
                "warranty",
                "Warranty",
                vals([
                    ("tarn", Text("Lifetime".to_owned())),
                    ("cairn", Text("Lifetime".to_owned())),
                    ("fell", Text("Lifetime".to_owned())),
                ]),
            ),
        ],
    )
    .recommended_id(Some("tarn".to_owned()))
    .on_choose(|_| {})
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Spec compare",
        "Two to four products side by side: differences in full ink, shared rows quieter, the best value ticked.",
        [
            example("Spec compare", spec_compare(packs().default_only_differences(true))),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(spec_compare(packs().chosen_id(Some("cairn".to_owned()))))
                    .child(spec_compare(SpecCompareProps::new(
                        vec![CompareProduct::new("tarn", "Tarn 22 L", 138.0)],
                        Vec::new(),
                    )))
                    .child(spec_compare(SpecCompareProps::default().loading(true))),
            ),
        ],
    )
    .into_element()
}

/// Opens the matching rows.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "spec-compare-fold")?;
    s.frame("unfolded")?;
    Ok(())
}
