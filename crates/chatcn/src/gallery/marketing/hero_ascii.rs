//! Hero ASCII gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{HeroAsciiProps, hero_ascii};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Hero ASCII",
        "A timed text-to-image reveal.",
        [
            example(
                "Demo",
                hero_ascii(
                    HeroAsciiProps::default()
                        .title("A closer look at the workspace.".to_owned())
                        .src(crate::gallery::content::picture(240, 150, [90, 175, 180], [40, 51, 92]))
                        .alt("A blue gradient study".to_owned())
                        .url("example.test/workspace".to_owned())
                        .rows(vec!["::--==++**##%%@@".repeat(3); 8])
                        .duration(350),
                ),
            ),
            example(
                "Missing shot",
                hero_ascii(
                    HeroAsciiProps::default()
                        .title("A look at the editor.".to_owned())
                        .image_start(true)
                        .frame(false)
                        .columns(Some(48)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.wait(std::time::Duration::from_millis(400));
    s.frame("revealed")?;
    Ok(())
}
