//! System prompt editor: a support prompt with history, line numbers, the token budget and the states.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, clock};

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::playground::{PromptVersion, system_prompt_editor};

/// The demo prompt.
pub const PROMPT: &str = "<role>
You are the support agent for Parcelpoint, a shipping API used by online stores.
You are talking to {{customer_name}}, who is on the {{plan}} plan.
</role>

<rules>
- Answer in {{language}}. Keep replies under 120 words unless asked for more.
- Quote API fields in backticks, for example `label.tracking_url`.
- Never promise refunds. Offer to open a billing ticket instead.
- If a request needs account access, ask for the order ID and stop there.
</rules>

<context>
Today is {{today}}. Carrier delays: {{carrier_status}}.
</context>";

fn known() -> Option<Vec<String>> {
    Some(
        ["customer_name", "plan", "language", "today", "carrier_status"]
            .map(str::to_owned)
            .to_vec(),
    )
}

fn versions() -> Vec<PromptVersion> {
    vec![
        PromptVersion::new("v3", PROMPT, "2 h ago")
            .label(Some("v3".to_owned()))
            .author(Some("Maya".to_owned())),
        PromptVersion::new(
            "v2",
            PROMPT.replace("\n- Never promise refunds. Offer to open a billing ticket instead.", ""),
            "yesterday",
        )
        .label(Some("v2".to_owned()))
        .author(Some("Maya".to_owned())),
        PromptVersion::new("v1", "You are the support agent for Parcelpoint.", "3 days ago")
            .label(Some("v1".to_owned())),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let saved = Signal::new(PROMPT.to_owned());
        let long: String = (1..=40)
            .map(|k| format!("- Rule {k}: answer in {{{{language}}}} and keep the reply short and specific."))
            .collect::<Vec<_>>()
            .join("\n");
        let states = gui::div()
            .display(Display::Grid)
            .grid_columns(gui::style::Tracks::repeat(2, gui::Track::Fr(1.0)))
            .gap(20.0)
            .child(labelled(
                "Empty",
                system_prompt_editor()
                    .placeholder("You are a support agent for a payments API. Answer in two short paragraphs\u{2026}")
                    .on_save(|_, s| s.saved()),
            ))
            .child(labelled(
                "Unknown variable",
                system_prompt_editor()
                    .default_value(PROMPT.replace("{{customer_name}}", "{{custmer_name}}"))
                    .variables(known())
                    .max_height(200.0)
                    .on_save(|_, s| s.saved()),
            ))
            .child(labelled(
                "Save fails: edit, then save",
                system_prompt_editor()
                    .default_value(
                        "You are a release notes writer. Summarize the merged pull requests for {{version}} in plain \
                         language.",
                    )
                    .on_save(|_, s| {
                        let _ = clock::after(Duration::from_millis(600), move || {
                            s.fail("Couldn't save: the prompt store is read only right now. Try again in a minute.");
                        });
                    }),
            ))
            .child(labelled(
                "Read only",
                system_prompt_editor()
                    .title("Production prompt")
                    .default_value(PROMPT)
                    .read_only(true)
                    .max_height(200.0),
            ));
        page_frame(
            "System prompt editor",
            "A text area for system prompts with variable highlighting, a token count against a budget, version \
             history, unsaved changes and Cmd/Ctrl+S to save.",
            [
                example(
                    "System prompt editor",
                    system_prompt_editor()
                        .value(move || saved.get())
                        .variables(known())
                        .versions(versions())
                        .token_budget(Some(400))
                        .on_save(move |text, s| {
                            let _ = clock::after(Duration::from_millis(500), move || {
                                if s.is_current() {
                                    saved.set(text.clone());
                                    s.saved();
                                }
                            });
                        }),
                ),
                example(
                    "Line numbers",
                    system_prompt_editor()
                        .default_value(long)
                        .line_numbers(true)
                        .max_height(240.0),
                ),
                example(
                    "Token budget",
                    stack(20.0)
                        .child(labelled(
                            "Near the budget, a custom counter",
                            system_prompt_editor()
                                .default_value(PROMPT)
                                .count_tokens(|t| t.split_whitespace().count().saturating_mul(4) / 3)
                                .token_budget(Some(160)),
                        ))
                        .child(labelled(
                            "Over the budget",
                            system_prompt_editor().default_value(PROMPT).token_budget(Some(100)),
                        )),
                ),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Ready, then an edit saved with the shortcut.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    crate::gallery::click_named(s, "system-prompt-editor-textarea")?;
    s.press(gui::NamedKey::End, gui::Modifiers::default());
    s.type_text(" Be brief.");
    s.settle()?;
    s.frame("edited")?;
    Ok(())
}
