//! Agent card: a coding agent whose status follows a scripted run (idle, running, done) beside a read-only research
//! agent, and a roster of rows.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use serde_json::json;
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::gallery::{example, page_frame};
use crate::planning::{AgentCardProps, AgentCardVariant, AgentStatus, agent_card};
use crate::stream::{ChatcnStream, Script, StreamStatus, script as run};

/// The coding agent's run: it edits a file, then is done.
#[must_use]
pub fn coding_run() -> Script {
    run()
        .wait(Duration::from_millis(400))
        .assistant()
        .tool_call("edit_file")
        .input(json!({ "path": "src/app/runs/page.tsx" }))
        .wait(Duration::from_millis(1_600))
        .output(json!({ "ok": true }))
        .build()
}

fn tools(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| (*s).to_owned()).collect()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(coding_run());
        let coding =
            move || {
                let status = match (stream.status(), stream.is_done(), stream.with_messages(<[_]>::is_empty)) {
                    (StreamStatus::Submitted | StreamStatus::Streaming, _, _) => AgentStatus::Running,
                    (StreamStatus::Error, _, _) => AgentStatus::Failed,
                    (_, true, false) => AgentStatus::Done,
                    _ => AgentStatus::Idle,
                };
                AgentCardProps::new("Coding agent")
                .description(Some(
                    "Plans and edits code in this repository. Asks before it runs commands or touches files outside \
                     src."
                        .to_owned(),
                ))
                .model(Some("claude-sonnet-5-5".to_owned()))
                .tools(tools(&["read_file", "edit_file", "search_code", "run_command", "web_fetch", "git_diff"]))
                .status(status)
            };
        let cards = div()
            .display(Display::Flex)
            .align_items(Align::Start)
            .gap(16.0)
            .child(
                div().width(380.0).child(
                    agent_card(coding)
                        .action(button(ButtonVariant::Ghost, ButtonSize::Sm).child("Edit"))
                        .action(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("agent-card-open")
                                .child("Open run")
                                .on_click(move |_| stream.start()),
                        ),
                ),
            )
            .child(
                div().width(380.0).child(agent_card(
                    AgentCardProps::new("Research agent")
                        .description(Some(
                            "Searches the web and our docs, then answers with citations. Read only.".to_owned(),
                        ))
                        .model(Some("claude-opus-5-5".to_owned()))
                        .tools(tools(&["web_search", "web_fetch", "read_file"])),
                )),
            );
        let roster = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(480.0)
            .children(
                [
                    ("Coding agent", "claude-sonnet-5-5", AgentStatus::Running),
                    ("Research agent", "claude-opus-5-5", AgentStatus::Idle),
                    ("Review agent", "claude-sonnet-5-5", AgentStatus::Waiting),
                    ("Docs agent", "claude-haiku-5-5", AgentStatus::Done),
                    ("Deploy agent", "claude-haiku-5-5", AgentStatus::Failed),
                    ("Billing agent", "claude-haiku-5-5", AgentStatus::Offline),
                ]
                .map(|(name, model, status)| {
                    agent_card(
                        AgentCardProps::new(name)
                            .model(Some(model.to_owned()))
                            .status(status)
                            .variant(AgentCardVariant::Row),
                    )
                }),
            );
        page_frame(
            "Agent card",
            "Who an agent is: name, what it does, the model behind it, the tools it may call and what it is doing now.",
            [example("Agent card", cards), example("Roster", roster)],
        )
    })
    .into_element()
}

/// Idle, running, done.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("idle")?;
    s.wait(Duration::from_millis(800));
    s.frame("running")?;
    s.wait(Duration::from_millis(2_000));
    s.frame("done")?;
    Ok(())
}
