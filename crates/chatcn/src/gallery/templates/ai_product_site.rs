//! AI Product Site gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::templates::{AiProductSiteProps, TemplateLayout, ai_product_site};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the interactive gallery example.
pub fn render() -> Element {
    page_frame(
        "AI Product Site",
        "A product site with interactive demos, API examples and a usage-based price calculator.",
        [example(
            "AI Product Site",
            gui::div().height(710.0).child(ai_product_site(
                AiProductSiteProps::default().layout(TemplateLayout::Desktop),
            )),
        )],
    )
    .into_element()
}

/// Exercise the gallery example in a scenario.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("site")?;
    click_named(s, "product-nav-faq")?;
    s.frame("faq")?;
    click_named(s, "product-faq-disclosure")?;
    s.frame("answer")?;
    Ok(())
}
