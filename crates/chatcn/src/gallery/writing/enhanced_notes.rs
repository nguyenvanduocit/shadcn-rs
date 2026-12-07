//! Enhanced notes gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::writing::{EnhancedNotesProps, NoteLine, NoteSection, NotesStatus, enhanced_notes};

fn sections() -> Vec<NoteSection> {
    vec![
        NoteSection::new(
            "where",
            "Where we are",
            vec![
                NoteLine::yours("l1", "beta 1,140 inspectors, failures 4.1 → 0.6 %"),
                NoteLine::yours("l2", "photos on 3G still failing"),
                NoteLine::added(
                    "l3",
                    "Nearly all remaining failures are photo uploads over 12 MB on 3G; text records sync fine.",
                )
                .at(Some(198_000))
                .depth(1),
            ],
        ),
        NoteSection::new(
            "photos",
            "Photos",
            vec![
                NoteLine::yours("l4", "compress on device"),
                NoteLine::added(
                    "l5",
                    "Keep the original on the device until the upload is confirmed, then drop it.",
                )
                .at(Some(365_000))
                .depth(1),
                NoteLine::added(
                    "l6",
                    "Cap images at 2,048 px on the long edge; inspectors never zoom past that.",
                )
                .at(Some(580_000))
                .depth(1),
            ],
        ),
        NoteSection::new(
            "rollout",
            "Rollout",
            vec![
                NoteLine::yours("l7", "10 % on the 16th"),
                NoteLine::added(
                    "l8",
                    "The remaining regions follow two weeks later if failures stay under 1 %.",
                )
                .at(Some(1_324_000))
                .depth(1),
            ],
        ),
    ]
}

/// Notes filled in from the transcript, then empty, loading, an error that keeps your notes, only mine and read
/// only.
pub fn render() -> Element {
    let notes = Signal::new(sections());
    let active = Signal::new(None::<String>);
    let title = "Offline sync rollout review";
    let meta = Some("Tue 3 Nov · 38 min · Ines Okafor, Tomas Lindqvist, Ruth Adeyemi".to_owned());
    page_frame(
        "Enhanced notes",
        "Your lines in ink, what the assistant added a gray step back.",
        [
            example(
                "After the meeting",
                enhanced_notes(move || {
                    EnhancedNotesProps::new(title, notes.get())
                        .meta(meta.clone())
                        .status(NotesStatus::Done)
                        .active_line_id(active.get())
                        .on_source(move |l| active.set(Some(l.id)))
                        .on_line_change(move |id, t| {
                            notes.update(|s| {
                                for l in s.iter_mut().flat_map(|s| s.lines.iter_mut()) {
                                    if l.id == id {
                                        l.text.clone_from(&t);
                                        l.edited = true;
                                    }
                                }
                            });
                        })
                }),
            ),
            example(
                "During the meeting",
                enhanced_notes(EnhancedNotesProps::new(title, Vec::new())),
            ),
            example(
                "Enhancing",
                enhanced_notes(EnhancedNotesProps::new(title, sections()).status(NotesStatus::Enhancing)),
            ),
            example(
                "An error that keeps your notes",
                enhanced_notes(
                    EnhancedNotesProps::new(
                        title,
                        sections()
                            .into_iter()
                            .map(|mut s| {
                                s.lines.retain(NoteLine::is_mine);
                                s
                            })
                            .collect(),
                    )
                    .status(NotesStatus::Error)
                    .error(Some(
                        "The transcript could not be read. Check the recording finished uploading.".into(),
                    ))
                    .on_retry(|| {}),
                ),
            ),
            example(
                "Only mine",
                enhanced_notes(EnhancedNotesProps::new(title, sections())).default_show_added(false),
            ),
            example(
                "Read only",
                enhanced_notes(
                    EnhancedNotesProps::new(title, sections())
                        .disabled(true)
                        .on_source(|_| {}),
                ),
            ),
        ],
    )
    .into_element()
}

/// Play a source, then show only mine.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "enhanced-notes-source")?;
    s.frame("played")?;
    click_named(s, "enhanced-notes-only-mine")?;
    s.frame("only mine")?;
    Ok(())
}
