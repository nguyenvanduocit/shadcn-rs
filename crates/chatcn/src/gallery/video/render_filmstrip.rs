//! Gallery for render filmstrip.
use crate::gallery::{example, page_frame};
use crate::video::{
    FilmstripFrame, FilmstripFrameStatus, FilmstripLayout, FilmstripStatus, RenderFilmstripProps, render_filmstrip,
};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Render Filmstrip",
        "Finished frames arrive independently while pending and failed slots keep their place.",
        [example(
            "Interactive preview",
            render_filmstrip(
                RenderFilmstripProps::default()
                    .status(FilmstripStatus::Rendering)
                    .layout(FilmstripLayout::Grid)
                    .frames(vec![
                        FilmstripFrame::default()
                            .id("a".into())
                            .status(FilmstripFrameStatus::Ready),
                        FilmstripFrame::default().id("b".into()),
                        FilmstripFrame::default()
                            .id("c".into())
                            .status(FilmstripFrameStatus::Failed),
                    ]),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("rendering")?;
    Ok(())
}
