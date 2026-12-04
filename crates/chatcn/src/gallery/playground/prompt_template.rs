//! Prompt template: a support reply to fill, required variables marked, the stacked layout and the states.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::playground::{PromptTemplateLayout, PromptVariable, PromptVariableKind, prompt_template};

const SUPPORT: &str = "Write a reply to {{customer_name}} about their support ticket.

Their message:
\"\"\"
{{customer_message}}
\"\"\"

Tone: {{tone:friendly and direct}}. Reply in {{language}}.
Mention the tracking link {{tracking_url}} only if the message asks where the parcel is.
Sign off as {{agent_name:the Parcelpoint support team}}.";

const INCIDENT: &str = "Summarize the incident {{incident_id}} for {{audience}}.

Timeline from the on-call channel:
{{timeline}}

Keep it under {{word_limit:150}} words and end with the follow-up owner.";

fn support_variables() -> Vec<(String, PromptVariable)> {
    vec![
        (
            "customer_message".to_owned(),
            PromptVariable::default().kind(PromptVariableKind::Multiline),
        ),
        (
            "tone".to_owned(),
            PromptVariable::default()
                .description(Some("How the reply should sound.".to_owned()))
                .kind(PromptVariableKind::Select)
                .options(
                    ["friendly and direct", "formal", "apologetic"]
                        .map(str::to_owned)
                        .to_vec(),
                ),
        ),
        (
            "language".to_owned(),
            PromptVariable::default().kind(PromptVariableKind::Select).options(
                ["English", "German", "Swedish", "Vietnamese"]
                    .map(str::to_owned)
                    .to_vec(),
            ),
        ),
        (
            "tracking_url".to_owned(),
            PromptVariable::default()
                .label(Some("Tracking link".to_owned()))
                .placeholder(Some("https://track.parcelpoint.dev/\u{2026}".to_owned()))
                .required(Some(false)),
        ),
    ]
}

fn incident_variables() -> Vec<(String, PromptVariable)> {
    vec![
        (
            "incident_id".to_owned(),
            PromptVariable::default().label(Some("Incident ID".to_owned())),
        ),
        (
            "audience".to_owned(),
            PromptVariable::default()
                .kind(PromptVariableKind::Select)
                .options(["Engineering", "Support", "Customers"].map(str::to_owned).to_vec()),
        ),
        (
            "timeline".to_owned(),
            PromptVariable::default()
                .kind(PromptVariableKind::Multiline)
                .placeholder(Some("14:02 Alerts fire for label creation latency\u{2026}".to_owned())),
        ),
    ]
}

fn filled() -> Vec<(String, String)> {
    vec![
        ("customer_name".to_owned(), "Jonas Lindqvist".to_owned()),
        (
            "customer_message".to_owned(),
            "Order #48213 says delivered but nothing arrived. The photo shows a door that isn't mine.".to_owned(),
        ),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let states = stack(20.0)
            .child(labelled(
                "No variables",
                prompt_template("Summarize the conversation so far in three bullet points.").title("Summary"),
            ))
            .child(labelled(
                "Running",
                prompt_template(SUPPORT)
                    .title("Support reply")
                    .variables(support_variables())
                    .default_values(filled())
                    .running(true),
            ))
            .child(labelled(
                "Disabled",
                prompt_template(INCIDENT)
                    .title("Incident summary")
                    .variables(incident_variables())
                    .disabled(true),
            ));
        page_frame(
            "Prompt template",
            "Fill a prompt template's variables: text, multiline and select fields with a live preview, required \
             validation, copy and Run.",
            [
                example(
                    "Fill a template",
                    prompt_template(SUPPORT)
                        .title("Support reply")
                        .variables(support_variables())
                        .default_values(filled())
                        .on_run(|_, _| {}),
                ),
                example(
                    "Required variables",
                    prompt_template(INCIDENT)
                        .title("Incident summary")
                        .variables(incident_variables())
                        .default_values(vec![("incident_id".to_owned(), "INC-2291".to_owned())])
                        .show_errors(true),
                ),
                example(
                    "Stacked layout",
                    prompt_template(SUPPORT)
                        .title("Support reply")
                        .variables(support_variables())
                        .default_values(filled())
                        .layout(PromptTemplateLayout::Stacked),
                ),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Ready, then Run with a required variable empty.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    crate::gallery::click_named(s, "prompt-template-run")?;
    s.frame("checked")?;
    Ok(())
}
