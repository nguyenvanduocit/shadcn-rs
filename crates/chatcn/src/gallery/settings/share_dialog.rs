//! Gallery for share-dialog.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{ShareDialogProps, share_dialog};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    gui::component::once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .user("What should we finish this week?")
                .assistant()
                .text("Review the brief and schedule a design review.")
                .build(),
        );
        let link = gui::Signal::new(None::<String>);
        share_dialog(move || {
            ShareDialogProps::default()
                .chat_title("Project planning".into())
                .messages(stream.messages())
                .link(link.get())
                .on_create_link(move |_| link.set(Some("https://example.test/s/planning".into())))
                .on_delete_link(move || link.set(None))
        })
    })
    .into_element()
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame(
        "Share dialog",
        "",
        [example("Create or remove a snapshot link", preview())],
    )
    .into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "share-dialog-trigger")?;
    s.frame("snapshot")?;
    click_named(s, "share-dialog-create")?;
    s.frame("linked")?;
    Ok(())
}
