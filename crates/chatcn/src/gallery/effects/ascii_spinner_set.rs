//! ASCII spinner set examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "ASCII spinner set",
        "Run terminal spinners in fixed-width character cells.",
        [
            example(
                "Preview",
                ascii_spinner_set(
                    AsciiSpinnerSetProps::default()
                        .kind(AsciiSpinnerKind::BrailleSnake)
                        .label("Indexing the workspace".into()),
                ),
            ),
            example(
                "Alternate state",
                ascii_spinner_set(
                    AsciiSpinnerSetProps::default()
                        .kind(AsciiSpinnerKind::BounceBall)
                        .still(true),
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
