//! API key input: bring your own key, the states, and one field per provider.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, clock, div};

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::playground::{ApiKeySaved, ApiKeyStatus, ApiKeyValidation, KeyFormat, api_key_formats, api_key_input};
use crate::theme::use_chatcn;

/// A sample key, not real.
pub const SAMPLE: &str = "sk-ant-api03-chatcnDemoKeyNotReal_7hQ2vX9pL4mR8tK1wZa9F2";

fn anthropic() -> KeyFormat {
    api_key_formats()
        .into_iter()
        .next()
        .unwrap_or_else(|| KeyFormat::new("Anthropic", &["sk-ant-"], 24))
}

fn saved() -> ApiKeySaved {
    ApiKeySaved::of(SAMPLE)
        .added_at(Some("3 days ago".to_owned()))
        .added_by(Some("Priya Natarajan".to_owned()))
        .last_used_at(Some("2 h ago".to_owned()))
}

/// A plain shape standing in for a provider's mark.
fn mark(hue: u16) -> impl Fn() -> gui::Div {
    move || {
        let c = use_chatcn();
        div().size(16.0).radius(4.0).background(move || c.get().gray.get(hue))
    }
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let demo = api_key_input("Anthropic API key")
            .format(Some(anthropic()))
            .description(Some(
                "Stored encrypted in your workspace. Requests from this playground bill your account.".to_owned(),
            ))
            .on_validate(|key, check| {
                // A stand-in for a server check: answers after 600 ms.
                let _ = clock::after(Duration::from_millis(600), move || {
                    if key.ends_with("a9F2") {
                        check.answer(ApiKeyValidation::valid(Some("3 models available.".to_owned())));
                    } else {
                        check.answer(ApiKeyValidation::invalid(None));
                    }
                });
            })
            .on_save(|key, save| {
                let _ = clock::after(Duration::from_millis(300), move || {
                    save.saved(ApiKeySaved::of(&key).added_at(Some("just now".to_owned())));
                });
            })
            .on_remove(|| {});
        let state = |label: &'static str, field: crate::playground::ApiKeyInput| {
            labelled(label, field.format(Some(anthropic())))
        };
        let states = stack(20.0)
            .child(state("Empty", api_key_input("Anthropic API key").on_save(|_, _| {})))
            .child(state(
                "Typed, masked until focused",
                api_key_input("Anthropic API key")
                    .default_value(SAMPLE)
                    .on_save(|_, _| {}),
            ))
            .child(state(
                "Checking",
                api_key_input("Anthropic API key")
                    .default_value(SAMPLE)
                    .status(Some((ApiKeyStatus::Validating, None))),
            ))
            .child(state(
                "Key works",
                api_key_input("Anthropic API key").default_value(SAMPLE).status(Some((
                    ApiKeyStatus::Valid,
                    Some("Claude Sonnet 5.5 and Claude Haiku 5.5 are available.".to_owned()),
                ))),
            ))
            .child(state(
                "Rejected by the provider",
                api_key_input("Anthropic API key").default_value(SAMPLE).status(Some((
                    ApiKeyStatus::Invalid,
                    Some("Anthropic says this key was revoked. Create a new one in the console.".to_owned()),
                ))),
            ))
            .child(state(
                "Check failed",
                api_key_input("Anthropic API key")
                    .default_value(SAMPLE)
                    .status(Some((ApiKeyStatus::Error, None))),
            ))
            .child(state(
                "Saved",
                api_key_input("Anthropic API key")
                    .description(Some("Used by every run in this workspace.".to_owned()))
                    .default_saved(Some(saved()))
                    .on_remove(|| {}),
            ))
            .child(state(
                "Confirm remove",
                api_key_input("Anthropic API key")
                    .default_saved(Some(saved()))
                    .default_confirming_remove(true)
                    .on_remove(|| {}),
            ))
            .child(state(
                "Disabled",
                api_key_input("Anthropic API key")
                    .description(Some("Only workspace admins can change the key.".to_owned()))
                    .disabled(true)
                    .on_save(|_, _| {}),
            ));
        let providers = api_key_formats()
            .into_iter()
            .zip([200_u16, 400, 500, 600, 700, 800])
            .fold(stack(16.0), |s, (f, hue)| {
                let label = format!("{} API key", f.provider);
                s.child(api_key_input(label).format(Some(f)).logo(mark(hue)).on_save(|_, _| {}))
            });
        page_frame(
            "API key input",
            "A bring-your-own-key field: masked as prefix and last four, a reveal toggle, paste cleanup, a format \
             check per provider, an optional live check, a saved state and a confirmed remove.",
            [
                example("Bring your own key", demo),
                example("States", states),
                example("Provider keys", providers),
            ],
        )
    })
    .into_element()
}

/// The demo, the states, revealing a key.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    crate::gallery::click_named(s, "api-key-input-reveal")?;
    s.wait(Duration::from_millis(200));
    s.frame("revealed")?;
    Ok(())
}
