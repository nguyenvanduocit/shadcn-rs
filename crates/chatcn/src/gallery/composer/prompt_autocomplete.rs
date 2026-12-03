//! Prompt autocomplete: a bookshop chain's sales assistant suggests the rest of the question, taken word by word or
//! whole, and the states (several suggestions, empty, nothing to suggest, streaming, disabled).

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};

use crate::composer::{CompletionRequest, PromptAutocompleteProps, PromptInputProps, SendStatus, prompt_autocomplete};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The demo's completions: what follows a draft, by its start.
#[must_use]
pub fn suggest(text: &str) -> Vec<String> {
    let known: [(&str, &[&str]); 3] = [
        (
            "Compare weekly",
            &[
                " sales of the Lisbon and Porto shops since March",
                " returns across all shops this quarter",
                " footfall before and after the window refit",
            ],
        ),
        ("Which titles", &[" sold out in the Porto shop last weekend"]),
        ("Show stock", &[" levels for the autumn fiction table"]),
    ];
    known
        .iter()
        .find_map(|(start, rest)| {
            let typed = text.strip_prefix(start)?;
            let out: Vec<String> = rest
                .iter()
                .filter_map(|r| r.strip_prefix(typed).map(|_| (*r).to_owned()))
                .collect();
            (!out.is_empty()).then(|| {
                out.into_iter()
                    .map(|r| r.get(typed.len()..).unwrap_or("").to_owned())
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// A completion answered after a short search.
fn answer(request: CompletionRequest) {
    let found = suggest(request.text());
    gui::clock::after(Duration::from_millis(120), move || request.answer(found.clone()));
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let demo = prompt_autocomplete(
            PromptAutocompleteProps::default()
                .prompt(PromptInputProps::default().placeholder("Ask about sales, stock or a shop\u{2026}".to_owned()))
                .on_complete(answer),
        );
        let state = |caption: &'static str, props: PromptAutocompleteProps, value: &str| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .min_width(0.0)
                .child(text(caption).text_size(12.0).text_color(move || c.get().fg_subtle))
                .child(prompt_autocomplete(props.on_complete(answer)).default_value(value.to_owned()))
        };
        let states = div()
            .display(Display::Grid)
            .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Fr(1.0)])
            .gap(16.0)
            .child(state("Empty", PromptAutocompleteProps::default(), ""))
            .child(state(
                "Nothing to suggest, the composer works as usual",
                PromptAutocompleteProps::default(),
                "How did the signing on Saturday go?",
            ))
            .child(state(
                "A reply streaming: no suggestions",
                PromptAutocompleteProps::default().prompt(PromptInputProps::default().status(SendStatus::Streaming)),
                "Compare weekly",
            ))
            .child(state(
                "Disabled",
                PromptAutocompleteProps::default().prompt(
                    PromptInputProps::default()
                        .disabled(true)
                        .placeholder("Suggestions are off while you are offline.".to_owned()),
                ),
                "",
            ));
        page_frame(
            "Prompt autocomplete",
            "The composer with ghost completions after the caret: Tab takes the suggestion, Cmd Right the next word, \
             Alt ] the next suggestion, Escape hides it.",
            [example("Sales assistant", demo), example("States", states)],
        )
    })
    .into_element()
}

/// Type a start, take a word, cycle, take the rest.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "prompt-input-textarea")?;
    s.type_text("Compare weekly");
    s.settle()?;
    s.wait(Duration::from_millis(400));
    s.settle()?;
    s.frame("suggesting")?;
    let word = gui::Modifiers::default()
        .command(cfg!(target_os = "macos"))
        .control(!cfg!(target_os = "macos"));
    s.press(gui::NamedKey::ArrowRight, word);
    s.settle()?;
    s.frame("a word taken")?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.settle()?;
    s.frame("all taken")?;
    Ok(())
}
