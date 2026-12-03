//! Image grid: two, three and six pictures (the fourth tile says how many more).

use gui::component::once;
use gui::prelude::*;
use gui::{Element, div};

use crate::content::{ImageGridProps, ImageItem, image_grid};
use crate::gallery::content::picture;
use crate::gallery::{example, page_frame};

const HUES: [([u8; 3], [u8; 3]); 6] = [
    ([251, 146, 60], [124, 58, 237]),
    ([34, 197, 94], [14, 116, 144]),
    ([244, 63, 94], [250, 204, 21]),
    ([59, 130, 246], [16, 185, 129]),
    ([168, 85, 247], [236, 72, 153]),
    ([20, 184, 166], [99, 102, 241]),
];

fn images(n: usize) -> Vec<ImageItem> {
    HUES.iter()
        .take(n)
        .enumerate()
        .map(|(i, (a, b))| {
            ImageItem::new(format!("Variation {}", i.saturating_add(1))).source(picture(320, 240, *a, *b))
        })
        .collect()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Image grid",
            "Several pictures in one message, laid out by count; past four the last tile says how many more.",
            [
                example(
                    "Two",
                    div()
                        .width(420.0)
                        .child(image_grid(ImageGridProps::default().images(images(2)))),
                ),
                example(
                    "Three",
                    div()
                        .width(420.0)
                        .child(image_grid(ImageGridProps::default().images(images(3)))),
                ),
                example(
                    "Six",
                    div()
                        .width(420.0)
                        .child(image_grid(ImageGridProps::default().images(images(6)))),
                ),
            ],
        )
    })
    .into_element()
}
