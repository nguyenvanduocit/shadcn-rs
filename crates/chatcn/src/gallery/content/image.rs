//! Image: a loaded picture with a caption, one still loading and one that failed.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, div};

use crate::content::{ImageItem, ImageProps, message_image};
use crate::gallery::content::picture;
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let loaded = message_image(
            ImageProps::default().item(
                ImageItem::new("A dusk gradient over the bay")
                    .source(picture(480, 300, [251, 146, 60], [124, 58, 237]))
                    .caption(Some("Generated: dusk over the bay".to_owned())),
            ),
        );
        let loading = message_image(
            ImageProps::default().item(ImageItem::new("Still rendering").width(Some(480)).height(Some(300))),
        );
        let failed = message_image(
            ImageProps::default().item(ImageItem::new("A chart that failed").width(Some(480)).height(Some(300)).failed(true)),
        );
        page_frame(
            "Image",
            "A picture in a message: it fades in, opens in a lightbox and downloads; loading and failure hold its space.",
            [
                example("Loaded", div().width(420.0).child(loaded)),
                example("Loading", div().width(420.0).child(loading)),
                example("Failed", div().width(420.0).child(failed)),
            ],
        )
    })
    .into_element()
}
