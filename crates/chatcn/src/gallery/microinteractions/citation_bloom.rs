//! Gallery for citation bloom.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{CitationBloomProps, CitationBloomSource, citation_bloom};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Show the response in its native states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("citation-bloom")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Citation bloom",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(10.0)
                                .child(citation_bloom(
                                    CitationBloomProps::default()
                                        .index(2)
                                        .source(
                                            CitationBloomSource::new("Planning notes", "https://example.org/notes")
                                                .site(Some("Operations".into()))
                                                .quote(Some("The review moved to Friday.".into())),
                                        )
                                        .on_open_link(|_| {}),
                                ))
                        },
                    ),
                ),
                example(
                    "Held open",
                    citation_bloom(CitationBloomProps::default().index(3).open(Some(true)).source(
                        CitationBloomSource::new("Reference sheet", "https://example.org/reference"),
                    )),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "citation-bloom-chip")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
