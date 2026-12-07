//! Gallery for rate-limit-banner.
use crate::gallery::{example, page_frame};
use crate::settings::{RateLimitBannerProps, RateLimitState, rate_limit_banner};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    rate_limit_banner(
        RateLimitBannerProps::default()
            .state(RateLimitState::Reached)
            .model(Some("Atlas".into()))
            .fallback_model(Some("Atlas Mini".into()))
            .on_switch_model(|| {}),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Rate-limit-banner", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
