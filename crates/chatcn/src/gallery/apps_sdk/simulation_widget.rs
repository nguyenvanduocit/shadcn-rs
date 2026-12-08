//! Simulation widget gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Simulation widget",
            "Play the trajectory or compare investment assumptions.",
            [
                example(
                    "Interactive widget",
                    simulation_widget(
                        SimulationWidgetProps::default()
                            .title("Ball trajectory".to_owned())
                            .set_by_assistant(vec![SimulationParam::Angle]),
                    ),
                ),
                example(
                    "Alternate state",
                    simulation_widget(
                        SimulationWidgetProps::default()
                            .model(SimulationModel::CompoundInterest)
                            .title("Savings projection".to_owned()),
                    ),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "simulation-play")?;
    s.frame("changed")?;

    Ok(())
}
