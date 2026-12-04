//! Inline suggestion: ghost text after the caret in a plain text area; Tab accepts, Escape dismisses.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::gallery::{click_named, example, page_frame};
use crate::research::{InlineSuggestionProps, inline_suggestion};

/// A completion for `text`, as a model would give one: the rest of a known sentence it starts.
#[must_use]
pub fn complete(text: &str) -> Option<String> {
    const KNOWN: [&str; 3] = [
        "Long lines read slightly faster, but readers prefer shorter ones, so cap answers at about 68 characters.",
        "Meeting notes: we agreed to cap the message column and test it with five readers next week.",
        "Next step: measure ticket rates for two weeks after the change ships.",
    ];
    let t = text.trim_start();
    if t.len() < 4 {
        return None;
    }
    KNOWN
        .iter()
        .find_map(|k| k.strip_prefix(t))
        .filter(|rest| !rest.is_empty())
        .map(str::to_owned)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let text = Signal::new("Long lines".to_owned());
        let demo = div().max_width(560.0).child(
            inline_suggestion(move || {
                InlineSuggestionProps::default()
                    .suggestion(complete(&text.get()))
                    .label(Some("Notes".to_owned()))
                    .placeholder("Start typing a note\u{2026}".to_owned())
            })
            .value(text),
        );
        page_frame(
            "Inline suggestion",
            "Ghost text completion after the caret in a plain text area. Tab accepts, Escape dismisses.",
            [example("Ghost text", demo)],
        )
    })
    .into_element()
}

/// The ghost, then Tab accepts it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    click_named(s, "inline-suggestion-field")?;
    s.frame("ghost")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.settle()?;
    s.frame("accepted")?;
    Ok(())
}
