//! Connect first source gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{
    ConnectFirstSourceProps, FirstSourceProgress, FirstSourceProvider, FirstSourceStatus, connect_first_source,
};
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, script as stream_script};
use std::time::Duration;

fn connection() -> Element {
    gui::once::component(|| {
        // The page's own scope owns its timers: a click lands in the provider row, which Connecting removes.
        let scope = gui::Scope::new();
        let stage = gui::Signal::new(FirstSourceStatus::Pick);
        let question = gui::Signal::new(String::new());
        let run = ChatcnStream::new(
            stream_script()
                .user("When is the next milestone?")
                .assistant()
                .wait(Duration::from_millis(160))
                .text("The next milestone is scheduled for April.")
                .build(),
        );
        connect_first_source(
            ConnectFirstSourceProps::default()
                .providers(vec![FirstSourceProvider {
                    id: "notes".to_owned(),
                    name: "Project notes".to_owned(),
                    description: "Connect a workspace notebook.".to_owned(),
                    ..FirstSourceProvider::default()
                }])
                .source("Project notes".to_owned())
                .status(move || {
                    if stage.get() == FirstSourceStatus::Answering
                        && !run.status().is_busy()
                        && !run.messages().is_empty()
                    {
                        FirstSourceStatus::Ready
                    } else {
                        stage.get()
                    }
                })
                .progress(Some(FirstSourceProgress {
                    read: 14,
                    total: Some(30),
                    current: "Meeting notes".to_owned(),
                }))
                .suggestions(vec!["When is the next milestone?".to_owned()])
                .question(question)
                .answer(move || {
                    run.messages()
                        .into_iter()
                        .filter(|message| message.role == crate::contract::Role::Assistant)
                        .flat_map(|message| message.parts)
                        .filter_map(|part| match part {
                            crate::contract::ChatcnPart::Text { text, .. } => Some(text),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .citations(move || {
                    if stage.get() == FirstSourceStatus::Answering
                        && !run.status().is_busy()
                        && !run.messages().is_empty()
                    {
                        vec!["Project notes · Schedule".to_owned()]
                    } else {
                        Vec::new()
                    }
                })
                .on_pick(move |_| {
                    stage.set(FirstSourceStatus::Connecting);
                    let _timer = scope.run(|| {
                        gui::clock::after(Duration::from_millis(220), move || {
                            if stage.get_untracked() == FirstSourceStatus::Connecting {
                                stage.set(FirstSourceStatus::Reading);
                            }
                        })
                    });
                })
                .on_cancel(move || stage.set(FirstSourceStatus::Pick))
                .on_ask(move |text| {
                    question.set(text);
                    stage.set(FirstSourceStatus::Answering);
                    run.start();
                })
                .on_continue(|| {}),
        )
    })
    .into_element()
}

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Connect first source",
        "",
        [
            example("Connect first source", connection()),
            example(
                "Choose a source",
                connect_first_source(
                    ConnectFirstSourceProps::default()
                        .providers(vec![FirstSourceProvider {
                            id: "docs".to_owned(),
                            name: "Documents".to_owned(),
                            description: "Notes and working papers".to_owned(),
                            ..FirstSourceProvider::default()
                        }])
                        .on_pick(|_| {})
                        .on_upload(|| {}),
                ),
            ),
            example(
                "First answer",
                connect_first_source(
                    ConnectFirstSourceProps::default()
                        .status(FirstSourceStatus::Answering)
                        .question("When is the next milestone?".to_owned())
                        .answer("The next milestone is scheduled for April.".to_owned())
                        .citations(vec!["Project notes".to_owned()]),
                ),
            ),
            example(
                "Failed connection",
                connect_first_source(
                    ConnectFirstSourceProps::default()
                        .status(FirstSourceStatus::Error)
                        .on_retry(|| {}),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures the mounted state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "connect-first-source-provider")?;
    s.frame("connecting")?;
    s.wait(Duration::from_millis(250));
    s.settle()?;
    crate::gallery::click_named(s, "connect-first-source-question")?;
    s.wait(Duration::from_secs(1));
    s.settle()?;
    s.frame("answer")?;
    Ok(())
}
