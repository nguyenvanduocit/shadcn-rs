//! Dubbing panel example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{DubLanguage, DubLine, DubbingPanelProps, dubbing_panel};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    dubbing_panel(
        DubbingPanelProps::default()
            .source_language(DubLanguage {
                code: "en".into(),
                label: "English".into(),
                rtl: false,
            })
            .target_language(DubLanguage {
                code: "es".into(),
                label: "Spanish".into(),
                rtl: false,
            })
            .lines(vec![DubLine {
                id: "ferry".into(),
                source: "The ferry is leaving".into(),
                target: "Sale el ferry".into(),
                end: 2.0,
                ..Default::default()
            }])
            .duration(10.0),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Dubbing panel",
        "Review translations and their recorded takes.",
        [
            example("Dubbing panel", preview()),
            example(
                "Awaiting a translation",
                dubbing_panel(DubbingPanelProps::default().translating(true).lines(vec![DubLine {
                    id: "pending".into(),
                    source: "A breeze came in.".into(),
                    end: 4.0,
                    ..Default::default()
                }])),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready").map(|_| ())
}
