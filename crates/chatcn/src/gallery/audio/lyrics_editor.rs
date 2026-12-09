//! Lyrics editor example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{LyricsEditorProps, LyricsSection, LyricsSectionKind, lyrics_editor};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    lyrics_editor(LyricsEditorProps::default().sections(vec![LyricsSection {
        id: "verse".into(),
        kind: LyricsSectionKind::Verse,
        lines: vec!["Light on the water".into(), "Home on the tide".into()],
    }]))
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Lyrics editor",
        "Edit song sections and check the meter of each line.",
        [
            example("Lyrics editor", preview()),
            example(
                "Rewrite failure",
                lyrics_editor(
                    LyricsEditorProps::default()
                        .sections(vec![LyricsSection {
                            id: "bridge".into(),
                            kind: LyricsSectionKind::Bridge,
                            lines: vec!["One last line".into()],
                        }])
                        .errors(std::collections::BTreeMap::from([(
                            "bridge".into(),
                            "Rewrite failed. Try again.".into(),
                        )])),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready").map(|_| ())
}
