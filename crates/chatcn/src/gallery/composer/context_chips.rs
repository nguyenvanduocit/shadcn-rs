//! Context chips: files, a selection, links and a page in a composer's header slot, removable, with the overflow
//! folded into +N.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::composer::{
    ContextChipsProps, ContextItem, ContextKind, PromptInputProps, context_chips, prompt_input, prompt_input_submit,
};
use crate::gallery::{example, page_frame};

/// The demo's context.
#[must_use]
pub fn items() -> Vec<ContextItem> {
    vec![
        ContextItem::new("1", ContextKind::Page, "Pricing plans")
            .title(Some("https://tallyline.app/pricing".to_owned())),
        ContextItem::new("2", ContextKind::Selection, "billing.ts")
            .detail(Some("L118-164".to_owned()))
            .title(Some("src/server/billing.ts".to_owned())),
        ContextItem::new("3", ContextKind::File, "invoice.test.ts"),
        ContextItem::new("4", ContextKind::Folder, "src/server"),
        ContextItem::new("5", ContextKind::Url, "Stripe webhooks docs"),
        ContextItem::new("6", ContextKind::Image, "checkout.png"),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let attached = Signal::new(items());
        let composer = div().width(560.0).child(
            prompt_input(PromptInputProps::default().placeholder("Ask about this context\u{2026}"))
                .header(
                    move || attached.with(|v| !v.is_empty()),
                    move || {
                        context_chips(
                            ContextChipsProps::default()
                                .items(move || attached.get())
                                .on_remove(move |id| attached.update(|v| v.retain(|i| i.id != id))),
                        )
                    },
                )
                .actions(prompt_input_submit),
        );
        page_frame(
            "Context chips",
            "The context the agent reads with the next message: removable, with the overflow folded into +3.",
            [example("In a composer", composer)],
        )
    })
    .into_element()
}

/// Six items (three and +3), the overflow open, then one removed.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(std::time::Duration::from_millis(200));
    s.frame("chips")?;
    crate::gallery::click_named(s, "context-chips-more")?;
    s.wait(std::time::Duration::from_millis(250));
    s.frame("overflow")?;
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());
    s.settle()?;
    crate::gallery::click_named(s, "context-chip-remove")?;
    s.wait(std::time::Duration::from_millis(250));
    s.frame("removed")?;
    Ok(())
}
