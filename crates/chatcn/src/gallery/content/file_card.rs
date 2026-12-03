//! File card: a ready report, one generating, one failed, and the compact variant.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, div};

use crate::content::{FileCardProps, FileCardVariant, FileState, file_card};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let ready = file_card(
            FileCardProps::default()
                .name("quarterly-revenue-report-2026-q3-final.xlsx".to_owned())
                .size(Some(2_150_400))
                .on_download(|| {}),
        );
        let generating = file_card(
            FileCardProps::default()
                .name("summary.pdf".to_owned())
                .state(FileState::Generating)
                .progress(Some(0.42)),
        );
        let failed = file_card(
            FileCardProps::default()
                .name("export.csv".to_owned())
                .state(FileState::Error)
                .error_text(Some("The export timed out.".to_owned()))
                .on_retry(|| {}),
        );
        let compact = file_card(
            FileCardProps::default()
                .name("diagram.png".to_owned())
                .size(Some(84_000))
                .variant(FileCardVariant::Compact),
        );
        let column = div()
            .width(380.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(ready)
            .child(generating)
            .child(failed);
        page_frame(
            "File card",
            "A file an agent made: its type, size and state, with download, retry and a preview.",
            [example("Card", column), example("Compact", div().child(compact))],
        )
    })
    .into_element()
}
