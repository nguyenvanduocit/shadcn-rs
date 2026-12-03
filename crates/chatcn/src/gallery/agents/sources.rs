//! Sources: collapsed with stacked tiles, and expanded as a numbered list.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::agents::{SourcesProps, sources};
use crate::gallery::agents::samples::{self, stack};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    let list = stack(560.0, 24.0)
        .child(sources(SourcesProps::new(samples::sources()).on_open(|_| ())))
        .child(sources(SourcesProps::new(samples::sources()).on_open(|_| ())).default_open(true));
    page_frame(
        "Sources",
        "The sources behind an answer: letter tiles and a count, opening into a numbered list.",
        [example("Sources", list)],
    )
    .into_element()
}

/// The first row opens.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("collapsed and open")?;
    crate::gallery::click_named(s, "sources-header")?;
    s.frame("both open")?;
    Ok(())
}
