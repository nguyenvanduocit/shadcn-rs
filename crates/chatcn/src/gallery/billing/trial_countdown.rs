//! Trial countdown gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{TrialAfter, TrialCountdownProps, TrialVariant, trial_countdown};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Trial countdown",
        "",
        [
            example(
                "Trial countdown",
                trial_countdown(
                    TrialCountdownProps::default()
                        .now(Some(std::time::UNIX_EPOCH))
                        .started_at(Some(std::time::UNIX_EPOCH))
                        .ends_at(std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(604800)))
                        .after(TrialAfter::DowngradeTo("Free".to_owned())),
                ),
            ),
            example(
                "Timeline",
                trial_countdown(
                    TrialCountdownProps::default()
                        .variant(TrialVariant::Timeline)
                        .now(std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(604800)))
                        .started_at(Some(std::time::UNIX_EPOCH))
                        .ends_at(std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(1209600)))
                        .after(TrialAfter::Charge("$24.00".to_owned())),
                ),
            ),
            example(
                "Ended",
                trial_countdown(
                    TrialCountdownProps::default()
                        .variant(TrialVariant::Chip)
                        .now(Some(std::time::UNIX_EPOCH))
                        .ends_at(Some(std::time::UNIX_EPOCH)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures the mounted state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
