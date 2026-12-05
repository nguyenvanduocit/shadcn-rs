//! File library gallery.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{FileLibraryProps, LibraryFile, LibraryFileState, LibraryView, file_library};

const NOW: Duration = Duration::from_secs(20 * 86_400);

fn ago(secs: u64) -> Option<Duration> {
    Some(NOW.saturating_sub(Duration::from_secs(secs)))
}

fn files() -> Vec<LibraryFile> {
    vec![
        LibraryFile::new("1", "q3-research-readout-night-routes.pdf", 4_200_000)
            .kind(Some("PDF".into()))
            .chats(38)
            .chunks(Some(212))
            .last_used_at(ago(2_400))
            .added_at(ago(9 * 86_400))
            .added_by(Some("Rae".into())),
        LibraryFile::new("2", "ridership-2026.xlsx", 812_000)
            .kind(Some("Sheet".into()))
            .chats(17)
            .last_used_at(ago(3 * 3_600)),
        LibraryFile::new("3", "depot-interviews-week-3.docx", 286_000)
            .kind(Some("Doc".into()))
            .state(LibraryFileState::Indexing)
            .progress(Some(64)),
        LibraryFile::new("4", "platform-lighting-audit.pdf", 18_000_000)
            .kind(Some("PDF".into()))
            .state(LibraryFileState::Failed)
            .error(Some(
                "This PDF is a scan with no text layer. Turn on OCR for this source, then reindex.".into(),
            )),
        LibraryFile::new("5", "night-network-map-v4.png", 2_900_000)
            .kind(Some("Image".into()))
            .chats(5)
            .last_used_at(ago(6 * 86_400)),
        LibraryFile::new("6", "rider-call-recordings-june.m4a", 61_000_000)
            .kind(Some("Audio".into()))
            .state(LibraryFileState::NotIndexed),
        LibraryFile::new("7", "board-deck-winter-timetable.key", 9_900_000)
            .kind(Some("Slides".into()))
            .chats(2)
            .last_used_at(ago(2 * 86_400)),
    ]
}

/// A grid with actions; a list with a selection; details open; loading and empty.
pub fn render() -> Element {
    let list = Signal::new(files());
    page_frame(
        "File library",
        "Select files for bulk actions, switch views, or open one for its details.",
        [
            example(
                "Grid",
                file_library(move || {
                    FileLibraryProps::default()
                        .files(list.get())
                        .now(Some(NOW))
                        .on_action(move |a, ids| {
                            if a == crate::knowledge::LibraryAction::Remove {
                                list.update(|l| l.retain(|f| !ids.contains(&f.id)));
                            }
                        })
                }),
            ),
            example(
                "List view, two selected",
                file_library(
                    FileLibraryProps::default()
                        .files(files())
                        .now(Some(NOW))
                        .on_action(|_, _| {}),
                )
                .default_view(LibraryView::List)
                .default_selected(vec!["3".into(), "4".into()]),
            ),
            example(
                "Details open",
                file_library(
                    FileLibraryProps::default()
                        .files(files().into_iter().take(5).collect())
                        .now(Some(NOW)),
                )
                .default_view(LibraryView::List)
                .default_open_id(Some("4".into())),
            ),
            example("Loading", file_library(FileLibraryProps::default().loading(true))),
            example("Empty", file_library(FileLibraryProps::default())),
        ],
    )
    .into_element()
}

/// Select a file, open one, switch view.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("grid")?;
    click_named(s, "file-library-check")?;
    s.frame("selected")?;
    click_named(s, "file-library-open")?;
    s.frame("details")?;
    Ok(())
}
