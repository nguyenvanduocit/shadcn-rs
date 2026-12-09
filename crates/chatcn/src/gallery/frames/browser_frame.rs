//! Browser frame gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [example(
                "Browser workspace",
                browser_frame(
                    BrowserFrameProps::default()
                        .url("https://project.example/docs/start".into())
                        .loading(BrowserLoading::Progress(0.46))
                        .tabs(vec![
                            BrowserTab {
                                id: "docs".into(),
                                title: "Docs".into(),
                                icon: None,
                            },
                            BrowserTab {
                                id: "help".into(),
                                title: "Help".into(),
                                icon: None,
                            },
                        ]),
                    super::sample_screen(),
                ),
            )]
        };
        page_frame("Browser frame", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("loading")?;
    Ok(())
}
