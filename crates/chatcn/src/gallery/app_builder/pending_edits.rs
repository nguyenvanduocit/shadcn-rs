//! Visual edits waiting to be saved: numbered markers on the booking page and the bar above the composer, with its
//! save states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal, div};

use super::{booking_page, kiln, labelled, pick_tree};
use crate::app_builder::{
    EditKind, EditMarker, PendingEdit, PendingEditMarkersProps, PendingEditsProps, SaveStatus, pending_edit_markers,
    pending_edits, picked,
};
use crate::gallery::{click_named, example, page_frame};

/// The demo's edits: each on an element of the booking page, by its picker path.
pub(crate) fn edits() -> Vec<(PendingEdit, &'static str)> {
    vec![
        (
            PendingEdit::new("e1", "h1", "Headline", "Font size", "46 px", "40 px"),
            "0.1.0.0",
        ),
        (
            PendingEdit::new("e2", "p", "Intro", "Line height", "1.6", "1.5"),
            "0.1.0.1",
        ),
        (
            PendingEdit::new("e3", "button", "Primary button", "Fill", "#a8471f", "#c2410c").kind(EditKind::Color),
            "0.1.0.2.0",
        ),
        (
            PendingEdit::new("e4", "h2", "Section title", "Text", "This week", "Classes this week")
                .kind(EditKind::Text),
            "0.2.0",
        ),
    ]
}

fn markers() -> Vec<EditMarker> {
    let tree = pick_tree();
    edits()
        .into_iter()
        .filter_map(|(e, path)| picked(&tree, path).map(|p| EditMarker::new(e.id.clone(), p.rect, e.words())))
        .collect()
}

/// The demo, then the bar's save states.
pub fn render() -> Element {
    component(|| {
        let list: Signal<Vec<PendingEdit>> = Signal::new(edits().into_iter().map(|(e, _)| e).collect());
        let status = Signal::new(SaveStatus::Idle);
        let active: Signal<Option<String>> = Signal::new(None);
        let all = edits().into_iter().map(|(e, _)| e).collect::<Vec<_>>();
        page_frame(
            "Pending edits",
            "Visual edits wait here until saved. Hover a row to light its marker on the preview, undo one, or save \
             them all to code.",
            [
                example(
                    "Four edits on the booking page",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .width(762.0)
                        .child(
                            div()
                                .position(Position::Relative)
                                .height(380.0)
                                .overflow(Overflow::Hidden)
                                .radius(12.0)
                                .child(booking_page(kiln))
                                .child(pending_edit_markers(move || {
                                    let ids = list.with(|l| l.iter().map(|e| e.id.clone()).collect::<Vec<_>>());
                                    PendingEditMarkersProps::default()
                                        .markers(markers().into_iter().filter(|m| ids.contains(&m.id)).collect())
                                        .active_id(active.get())
                                        .on_active_change(move |id| active.set(id))
                                })),
                        )
                        .child(pending_edits(move || {
                            PendingEditsProps::default()
                                .edits(list.get())
                                .status(status.get())
                                .saved_to(Some("app/page.tsx".to_owned()))
                                .active_id(active.get())
                                .on_active_change(move |id| active.set(id))
                                .on_discard(move |id| list.update(|l| l.retain(|e| e.id != id)))
                                .on_discard_all(move || list.set(Vec::new()))
                                .on_save(move || status.set(SaveStatus::Saved))
                        })),
                ),
                example(
                    "Save states",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .width(560.0)
                        .child(labelled(
                            "Saving",
                            pending_edits(
                                PendingEditsProps::default()
                                    .edits(all.clone())
                                    .status(SaveStatus::Saving)
                                    .attached(false),
                            ),
                        ))
                        .child(labelled(
                            "Saved",
                            pending_edits(
                                PendingEditsProps::default()
                                    .status(SaveStatus::Saved)
                                    .saved_to(Some("app/page.tsx".to_owned()))
                                    .attached(false),
                            ),
                        ))
                        .child(labelled(
                            "Save failed",
                            pending_edits(
                                PendingEditsProps::default()
                                    .edits(all)
                                    .status(SaveStatus::Error)
                                    .error(Some(
                                        "app/page.tsx changed since these edits. Reload the preview, then save again."
                                            .to_owned(),
                                    ))
                                    .attached(false),
                            ),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Open the list, undo one edit, then save.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "pending-edits-count")?;
    s.frame("open")?;
    click_named(s, "pending-edits-undo")?;
    s.frame("one undone")?;
    click_named(s, "pending-edits-save")?;
    s.frame("saved")?;
    Ok(())
}
