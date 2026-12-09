//! AI pricing gallery example.
use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::blocks::{AiPricingModel, AiPricingPlan, AiPricingProps, ai_pricing};
use crate::gallery::{click_named, example, page_frame};

/// Mount the block and its deterministic fixture.
pub fn render() -> Element {
    component(|| {
        let models = vec![
            AiPricingModel {
                id: "quick".into(),
                name: "Quick".into(),
                credits_per_run: 3,
                recommended: true,
                attributes: vec![(
                    "speed".to_owned(),
                    crate::generative_ui::ComparisonValue::Text("Fast".to_owned()),
                )],
            },
            AiPricingModel {
                id: "deep".into(),
                name: "Deep".into(),
                credits_per_run: 9,
                recommended: false,
                attributes: vec![(
                    "speed".to_owned(),
                    crate::generative_ui::ComparisonValue::Text("Thorough".to_owned()),
                )],
            },
        ];
        let plans = vec![
            AiPricingPlan {
                id: "starter".into(),
                name: "Starter".into(),
                monthly: 900,
                yearly: 9000,
                credits: 2000,
                features: vec!["One workspace".into()],
                ..Default::default()
            },
            AiPricingPlan {
                id: "team".into(),
                name: "Team".into(),
                monthly: 2400,
                yearly: 24000,
                credits: 8000,
                overage_per_1k: 150,
                features: vec!["Shared workspaces".into(), "Flexible overage".into()],
                ..Default::default()
            },
            AiPricingPlan {
                id: "studio".into(),
                name: "Studio".into(),
                monthly: 4800,
                yearly: 48000,
                credits: 20_000,
                overage_per_1k: 100,
                features: vec!["Priority capacity".into()],
                ..Default::default()
            },
        ];
        let picked = Signal::new(String::new());
        page_frame(
            "AI pricing",
            "Compare monthly credits, model costs, and billing periods.",
            [example(
                "Interactive example",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.0)
                    .child(ai_pricing(
                        AiPricingProps::default()
                            .models(models)
                            .plans(plans)
                            .attributes(vec![crate::generative_ui::ComparisonAttribute::new(
                                "speed",
                                "Response profile",
                            )])
                            .on_select_plan(move |selection| picked.set(format!("Selected {}", selection.plan.name))),
                    ))
                    .child(gui::text_bound(move || picked.get())),
            )],
        )
    })
    .into_element()
}

/// Capture the significant states of the demo.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "ai-pricing-monthly")?;
    s.frame("monthly")?;
    Ok(())
}
