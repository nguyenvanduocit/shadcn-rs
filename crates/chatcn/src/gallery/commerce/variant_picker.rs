//! Variant picker: colours and sizes with availability per combination, and the states.

use std::collections::BTreeMap;

use gui::prelude::*;
use gui::{Color, Element, Scenario, ScenarioError, div};

use crate::commerce::{Variant, VariantGroup, VariantOption, VariantPickerProps, variant_picker};
use crate::gallery::{example, page_frame};

fn combo(color: &str, size: &str) -> BTreeMap<String, String> {
    [
        ("Color".to_owned(), color.to_owned()),
        ("Size (EU)".to_owned(), size.to_owned()),
    ]
    .into_iter()
    .collect()
}

/// A brogue in three colours and four sizes.
#[must_use]
pub fn brogue() -> VariantPickerProps {
    let sizes = ["40", "41", "42", "43"];
    let mut variants = Vec::new();
    for (ci, color) in ["moss", "tan", "slate"].iter().enumerate() {
        for (si, size) in sizes.iter().enumerate() {
            let mix = ci.saturating_mul(7).saturating_add(si.saturating_mul(3));
            let stock = u32::try_from(mix.checked_rem(6).unwrap_or(0)).unwrap_or(0);
            variants.push(Variant::new(combo(color, size), stock).price((*color == "slate").then_some(141.0)));
        }
    }
    VariantPickerProps::new(
        vec![
            VariantGroup::new(
                "Color",
                vec![
                    VariantOption::new("moss", "Moss").swatch(Some(Color::hex(0x6b_8f_7a))),
                    VariantOption::new("tan", "Tan").swatch(Some(Color::hex(0x8a_5a_3c))),
                    VariantOption::new("slate", "Slate").swatch(Some(Color::hex(0x3a_3f_48))),
                ],
            ),
            VariantGroup::new("Size (EU)", sizes.iter().map(|s| VariantOption::new(*s, *s)).collect()),
        ],
        variants,
    )
    .price(Some(131.0))
    .on_add(|_, reply| reply.done(None))
    .on_notify(|_, reply| reply.done(None))
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Variant picker",
        "Availability is worked out per combination; a sold out combination becomes a back in stock note.",
        [
            example(
                "Variant picker",
                variant_picker(brogue().default_selection(combo("moss", "42"))),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(24.0)
                    .child(variant_picker(brogue()))
                    .child(variant_picker(brogue().default_selection(combo("moss", "40"))))
                    .child(variant_picker(
                        brogue()
                            .default_selection(combo("tan", "41"))
                            .on_add(|_, reply| reply.failed("The cart is full.")),
                    ))
                    .child(variant_picker(brogue().disabled(true))),
            ),
        ],
    )
    .into_element()
}

/// Picks a size.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.click_text("43")?;
    s.settle()?;
    s.frame("picked")?;
    Ok(())
}
