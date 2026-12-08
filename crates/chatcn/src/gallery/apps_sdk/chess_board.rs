//! Chess board gallery.
use crate::apps_sdk::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Show the primary widget and an alternate state.
pub fn render() -> Element {
    gui::component::once::component(|| {
        page_frame(
            "Chess board",
            "Play a suggested move or navigate the board.",
            [
                example(
                    "Interactive widget",
                    chess_board(ChessBoardProps::default().suggestion(Some("e2e4".to_owned()))),
                ),
                example(
                    "Alternate state",
                    chess_board(
                        ChessBoardProps::default()
                            .orientation(ChessOrientation::Black)
                            .player(ChessPlayer::None),
                    ),
                ),
            ],
        )
    })
    .into_element()
}
/// Exercise the recorded page and capture its frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "chess-play-suggestion")?;
    s.frame("changed")?;

    Ok(())
}
