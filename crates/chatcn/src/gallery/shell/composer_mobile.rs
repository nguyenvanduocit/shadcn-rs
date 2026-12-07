//! Composer mobile gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{ComposerMobileProps, composer_mobile};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the composer mobile example.
pub fn render() -> Element {
    component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .user("Where is my shipment?")
                .assistant()
                .text("The shipment arrives Tuesday.")
                .build(),
        );
        page_frame(
            "Composer mobile",
            "Attach a source or enable tools while writing a message.",
            [example(
                "Composer mobile",
                composer_mobile(ComposerMobileProps::default().on_submit(move |_| stream.start())),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "composer-mobile-add")?;
    s.frame("tools open")?;
    click_named(s, "composer-mobile-tool")?;
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());
    s.frame("tool selected")?;
    Ok(())
}
