//! Web search tool: a finished search with its results, and one still searching.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::agents::{Source, ToolCallVariant, ToolWebSearchProps, tool_web_search};
use crate::contract::ToolDisplayState;
use crate::gallery::agents::samples::{self, stack};
use crate::gallery::{example, page_frame};

/// Seven results: the five samples and two more.
#[must_use]
pub fn results() -> Vec<Source> {
    let mut r = samples::sources();
    r.push(
        Source::new("https://nextjs.org/docs/app/building-your-application/routing/loading-ui-and-streaming")
            .title(Some("Streaming with Suspense".to_owned())),
    );
    r.push(
        Source::new("https://www.patterns.dev/react/streaming-ssr")
            .title(Some("Streaming server rendering".to_owned())),
    );
    r
}

/// The page.
pub fn render() -> Element {
    let list = stack(560.0, 8.0)
        .child(
            tool_web_search(
                ToolWebSearchProps::new(
                    "next.js loading.tsx not showing await in layout",
                    ToolDisplayState::OutputAvailable,
                )
                .results(results())
                .duration(Some(Duration::from_millis(1_300)))
                .on_open(|_| ()),
            )
            .default_open(true),
        )
        .child(tool_web_search(
            ToolWebSearchProps::new(
                "react 19 use() promise from server component",
                ToolDisplayState::InputAvailable,
            )
            .variant(ToolCallVariant::Inline),
        ));
    page_frame(
        "Web search tool",
        "A web search: the query and result count in the header, results as a quiet list.",
        [example("Web search", list)],
    )
    .into_element()
}

/// Show all reveals every result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("five results")?;
    crate::gallery::click_named(s, "tool-web-search-all")?;
    s.frame("all seven")?;
    Ok(())
}
