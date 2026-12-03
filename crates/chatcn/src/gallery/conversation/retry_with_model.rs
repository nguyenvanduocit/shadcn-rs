//! Retry with model (Pro): retry with a new seed or another model; every version kept and labelled.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use super::stack;
use crate::Role;
use crate::conversation::{
    MessageProps, ResponseVersion, RetryMode, RetryModel, RetryWithModelProps, message, message_action_copy,
    message_actions, response_versions, retry_with_model, use_response_versions,
};
use crate::gallery::{example, page_frame};

const REPLY: &str = "The ferry from Lagos to Sagres stops for the winter, so the coast bus at 08:15 is the way to make \
the 11:00 boat tour.";

fn models() -> Vec<RetryModel> {
    vec![
        RetryModel::new("sonnet", "Claude Sonnet 5.5").note(Some("Balanced".to_owned())),
        RetryModel::new("opus", "Claude Opus 5.5").note(Some("Most capable".to_owned())),
        RetryModel::new("astra", "GPT-6.1 Astra").note(Some("Fastest".to_owned())),
    ]
}

fn name_of(id: &str) -> String {
    models()
        .into_iter()
        .find(|m| m.id == id)
        .map_or_else(|| id.to_owned(), |m| m.name)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let v = use_response_versions(vec![
            ResponseVersion::new("v1", "Claude Sonnet 5.5").value(REPLY.to_owned()),
        ]);
        let next = gui::Signal::labeled("retry demo next", 2_usize);
        let current = move || {
            let name = v.current().map(|c| c.model).unwrap_or_default();
            models()
                .into_iter()
                .find(|m| m.name == name)
                .map_or_else(String::new, |m| m.id)
        };
        let busy = move || v.current().is_some_and(|c| c.pending);
        let retry = retry_with_model(RetryWithModelProps::new(models(), current).disabled(busy).on_retry(
            move |id, mode| {
                let n = next.get_untracked();
                next.set(n.saturating_add(1));
                let vid = format!("v{n}");
                v.add(ResponseVersion::new(vid.clone(), name_of(&id)).seed(mode == RetryMode::Seed));
                let _settle = gui::clock::after(Duration::from_millis(1200), move || v.settle(&vid, REPLY));
            },
        ));
        let live = stack(8.0)
            .width(620.0)
            .child(message(MessageProps::new(Role::Assistant)).text(REPLY.to_owned()))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .child(
                        message_actions()
                            .visible(true)
                            .child(message_action_copy("Copy", || REPLY.to_owned()))
                            .child(retry),
                    )
                    .child(response_versions(move || v.versions()).state(v)),
            );
        let three = vec![
            ResponseVersion::new("a", "Claude Sonnet 5.5"),
            ResponseVersion::new("b", "Claude Sonnet 5.5").seed(true),
            ResponseVersion::new("c", "GPT-6.1 Astra"),
        ];
        let states = stack(16.0)
            .child(response_versions(three).index(1_usize))
            .child(response_versions(vec![
                ResponseVersion::new("a", "Claude Sonnet 5.5"),
                ResponseVersion::new("b", "Claude Opus 5.5").pending(true),
            ]))
            .child(retry_with_model(
                RetryWithModelProps::new(models(), "astra".to_owned()).disabled(true),
            ));
        page_frame(
            "Retry with model",
            "Retry with a new seed or another model. Every version is kept, labelled with the model that wrote it.",
            [example("Retry", live), example("States", states)],
        )
    })
    .into_element()
}

/// The reply, then the menu.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("one version")?;
    crate::gallery::click_named(s, "retry-with-model")?;
    s.wait(Duration::from_millis(250));
    s.frame("menu")?;
    Ok(())
}
