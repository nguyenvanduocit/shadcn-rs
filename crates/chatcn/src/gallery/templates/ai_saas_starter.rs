//! AI SaaS Starter gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::templates::{AiSaasStarterProps, SaasUser, TemplateLayout, ai_saas_starter};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Build the interactive gallery example.
pub fn render() -> Element {
    page_frame(
        "AI SaaS Starter",
        "A state-routed demo from email verification through onboarding, metered chat, billing and settings.",
        [example(
            "AI SaaS Starter",
            ai_saas_starter(
                AiSaasStarterProps::default()
                    .product("Quire".into())
                    .user(SaasUser::default().email("demo@example.test".into()))
                    .layout(TemplateLayout::Desktop),
            ),
        )],
    )
    .into_element()
}

/// Exercise the gallery example in a scenario.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("sign-in")?;
    click_named(s, "saas-send-code")?;
    s.frame("verify")?;
    Ok(())
}
