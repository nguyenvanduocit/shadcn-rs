//! Collection board gallery.

use super::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{CollectionBoard, CollectionBoardProps, CollectionImage, collection_board};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the collection board example.
pub fn render() -> Element {
    page_frame(
        "Collection board",
        "Select images and organize them into boards.",
        [example(
            "Collection board",
            collection_board(
                CollectionBoardProps::default()
                    .images(vec![CollectionImage {
                        id: "study".into(),
                        image: sample().and_then(|r| r.image()),
                        alt: "Desert study".into(),
                        width: 64,
                        height: 48,
                        has_alpha: false,
                    }])
                    .default_boards(vec![CollectionBoard {
                        id: "edits".into(),
                        name: "Edits".into(),
                        ..Default::default()
                    }])
                    .on_delete(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "collection-board-image")?;
    s.frame("interaction")?;
    Ok(())
}
