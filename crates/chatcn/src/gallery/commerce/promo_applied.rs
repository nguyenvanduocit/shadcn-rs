//! Promo applied page: found codes, a ticket, a code waiting on a bigger order.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::commerce::{Promo, PromoAppliedProps, promo_applied};
use crate::gallery::{click_named, example, page_frame};

/// The codes the agent found.
#[must_use]
pub fn found() -> Vec<Promo> {
    vec![
        Promo::new("TRAIL15", "15% off outdoor gear", 20.7)
            .ends(Some("Sun 30 Nov".to_owned()))
            .scope(Some("Full-price items only".to_owned())),
        Promo::new("SHIPFREE", "Free delivery", 7.5),
    ]
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Promo applied",
        "A field and the codes found for this order; applied, a ticket with the saving and the new total.",
        [
            example(
                "Promo applied",
                promo_applied(
                    PromoAppliedProps::new(138.0)
                        .suggestions(found())
                        .on_apply(|code, answer| {
                            match found().into_iter().find(|p| p.code.eq_ignore_ascii_case(&code)) {
                                Some(p) => answer.done(Some(p)),
                                None => answer.failed("That code isn't valid. Check the spelling."),
                            }
                        }),
                ),
            ),
            example(
                "States",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(16.0)
                    .child(promo_applied(
                        PromoAppliedProps::new(138.0).default_promo(found().into_iter().next()),
                    ))
                    .child(promo_applied(PromoAppliedProps::new(138.0).default_promo(Some(
                        Promo::new("BIG25", "$25 off orders over $150", 25.0).min_spend(Some(150.0)),
                    ))))
                    .child(promo_applied(
                        PromoAppliedProps::new(138.0)
                            .default_code("AUTUMN10".to_owned())
                            .error(Some("AUTUMN10 ended on 31 October.".to_owned())),
                    ))
                    .child(promo_applied(
                        PromoAppliedProps::new(138.0).suggestions(found()).disabled(true),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Apply the first found code, then remove it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "promo-applied-use")?;
    s.frame("applied")?;
    click_named(s, "promo-applied-remove")?;
    s.frame("removed")?;
    Ok(())
}
