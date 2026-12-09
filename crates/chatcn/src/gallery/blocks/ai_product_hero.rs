//! AI product hero gallery example.
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::rc::Rc;
use std::time::Duration;

use crate::blocks::{AiProductHeroProps, ai_product_hero};
use crate::gallery::{click_named, example, page_frame};

/// Mount the block and its deterministic fixture.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "AI product hero",
            "A landing hero with an approval step and a recovering metric.",
            [example(
                "Interactive example",
                ai_product_hero(
                    AiProductHeroProps::default()
                        .title("Keep checkout healthy.".to_owned())
                        .description("Follow a rollback from investigation to recovery.".to_owned())
                        .note("The demo uses a scripted incident.".to_owned())
                        .primary_action(Some(Rc::new(|| {
                            shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Lg)
                                .child(gui::text("Connect your stack"))
                                .into_element()
                        }))),
                ),
            )],
        )
    })
    .into_element()
}

/// Capture the significant states of the demo.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(3000));
    s.frame("waiting-for-approval")?;
    click_named(s, "ai-product-hero-replay")?;
    s.frame("replayed")?;
    Ok(())
}
