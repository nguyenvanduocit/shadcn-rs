//! Web fetch tool: a page read with its title and excerpt, and a fetch that got an HTTP 503.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::agents::{ToolCallVariant, ToolWebFetchProps, tool_web_fetch};
use crate::contract::ToolDisplayState;
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    let list = stack(560.0, 8.0)
        .child(
            tool_web_fetch(
                ToolWebFetchProps::new(
                    "https://nextjs.org/docs/app/api-reference/file-conventions/loading",
                    ToolDisplayState::OutputAvailable,
                )
                .page_title(Some("File-system conventions: loading.js".to_owned()))
                .excerpt(Some(
                    "A loading file can create instant loading states built on Suspense. By default it is a Server \
                     Component, but it can also be a Client Component. In the same folder, loading.js nests inside \
                     layout.js."
                        .to_owned(),
                ))
                .duration(Some(Duration::from_millis(640)))
                .on_open(|_| ()),
            )
            .default_open(true),
        )
        .child(tool_web_fetch(
            ToolWebFetchProps::new("https://api.tallyline.app/v2/status", ToolDisplayState::OutputAvailable)
                .status(Some(503))
                .duration(Some(Duration::from_millis(2_200)))
                .variant(ToolCallVariant::Inline),
        ));
    page_frame(
        "Web fetch tool",
        "A page fetch: the address, the page title and an excerpt of what the agent read.",
        [example("Web fetch", list)],
    )
    .into_element()
}

/// The page as it is.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("fetched")?;
    Ok(())
}
