//! Eval Platform App gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::templates::{EvalPlatformAppProps, EvpExperiment, EvpRunState, EvpView, TemplateLayout, eval_platform_app};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Build the interactive gallery example.
pub fn render() -> Element {
    page_frame(
        "Eval Platform App",
        "Run prompt experiments, inspect regressions, and turn review decisions into dataset rows.",
        [example(
            "Eval Platform App",
            eval_platform_app(
                EvalPlatformAppProps::default()
                    .project("Returns assistant".into())
                    .default_view(EvpView::Experiments)
                    .experiments(vec![
                        EvpExperiment::default()
                            .id("v15".into())
                            .name("Returns v15".into())
                            .state(EvpRunState::Failed)
                            .error(Some("Scorer could not read the baseline".into())),
                    ])
                    .layout(TemplateLayout::Desktop),
            ),
        )],
    )
    .into_element()
}

/// Exercise the gallery example in a scenario.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("experiments")?;
    click_named(s, "eval-platform-open-run")?;
    s.frame("failure")?;
    Ok(())
}
