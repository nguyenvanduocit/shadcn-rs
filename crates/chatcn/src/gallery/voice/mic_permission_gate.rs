//! Microphone permission gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{
    MicGateRequest, MicGateStatus, MicGateVariant, MicPermissionGateProps, MicPlatform, mic_permission_gate,
};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Microphone permission",
        "",
        [
            example(
                "Microphone permission",
                mic_permission_gate(
                    MicPermissionGateProps::default()
                        .on_request(|request: MicGateRequest| request.finish(Some(MicGateStatus::Granted))),
                ),
            ),
            example(
                "Denied",
                mic_permission_gate(MicPermissionGateProps::default().status(Some(MicGateStatus::Denied))),
            ),
            example(
                "System blocked",
                mic_permission_gate(
                    MicPermissionGateProps::default()
                        .status(Some(MicGateStatus::SystemBlocked))
                        .platform(MicPlatform::Mac),
                ),
            ),
            example(
                "Inline",
                mic_permission_gate(
                    MicPermissionGateProps::default()
                        .variant(MicGateVariant::Inline)
                        .status(Some(MicGateStatus::InUse)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures this page's interaction states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "mic-permission-gate-allow")?;
    s.frame("granted")?;
    Ok(())
}
