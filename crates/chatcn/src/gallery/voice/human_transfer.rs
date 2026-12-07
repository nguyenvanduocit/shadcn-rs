//! Human transfer preview.
use crate::gallery::{example, page_frame};
use crate::voice::{HumanTransferProps, HumanTransferStatus, human_transfer};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Human transfer",
            "",
            [example(
                "Preview",
                human_transfer(
                    HumanTransferProps::default()
                        .status(HumanTransferStatus::Queued)
                        .team("Billing".to_owned())
                        .position(Some(2))
                        .wait_s(Some(45))
                        .reason("Confirm a refund".to_owned())
                        .on_cancel(|| {}),
                ),
            )],
        )
    })
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    Ok(())
}
