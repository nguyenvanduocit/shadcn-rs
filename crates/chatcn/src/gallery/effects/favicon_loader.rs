//! Favicon loader examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Favicon loader",
        "Publish a tab progress mark through an explicit host callback.",
        [
            example(
                "Preview",
                favicon_loader(
                    FaviconLoaderProps::default()
                        .preview(true)
                        .progress(Some(0.64))
                        .running_label("Working in the tab".into()),
                ),
            ),
            example(
                "Alternate state",
                favicon_loader(
                    FaviconLoaderProps::default()
                        .preview(true)
                        .status(FaviconStatus::Done)
                        .progress(Some(1.0)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
