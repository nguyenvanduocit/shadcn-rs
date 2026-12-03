//! Queued messages: a coding agent works on a scripted stream while two messages wait under it; a third steers and
//! goes in at the agent's next tool call, the rest send when the run ends. Beside it, the delivery states: steering
//! in flight, a failed delivery with Retry, long text, a narrow queue.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text};
use serde_json::json;

use crate::gallery::{example, page_frame};
use crate::planning::{
    QueueMode, QueueStatus, QueuedMessage, SubagentProps, SubagentStatus, queued_messages, subagent,
};
use crate::stream::{ChatcnStream, Script, script as run};
use crate::use_chatcn;

/// The run: two tool calls, then the answer. The steering message goes in between them.
#[must_use]
pub fn coding_run() -> Script {
    run()
        .user("Use the existing Skeleton component from components/ui instead of a new one.")
        .assistant()
        .tool_call("edit_file")
        .input(json!({ "path": "src/app/runs/layout.tsx" }))
        .wait(Duration::from_millis(1_400))
        .output(json!({ "ok": true }))
        .tool_call("edit_file")
        .input(json!({ "path": "src/app/runs/page.tsx" }))
        .wait(Duration::from_millis(1_400))
        .output(json!({ "ok": true }))
        .text("Switched both files to the shared Skeleton.")
        .build()
}

fn waiting() -> Vec<QueuedMessage> {
    vec![
        QueuedMessage::new("q1", "Also add a test for the empty runs list."),
        QueuedMessage::new("q2", "Then open a draft PR against main."),
        QueuedMessage::new("q3", "Use pnpm, not npm.").mode(QueueMode::Steer),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let stream = ChatcnStream::play(coding_run());
        let queue = Signal::new(waiting());
        // The runtime: a steering message goes in at the next tool boundary, the rest when the run ends.
        gui::watch(
            move || {
                let calls = stream.with_messages(|m| {
                    m.iter()
                        .flat_map(|m| m.parts.iter())
                        .filter(|p| matches!(p, crate::contract::ChatcnPart::Tool(t) if t.output.is_some()))
                        .count()
                });
                (calls, stream.is_done())
            },
            move |(calls, done), _| {
                if *done {
                    queue.set(Vec::new());
                } else if *calls >= 1 {
                    queue.update(|q| q.retain(|m| m.mode != QueueMode::Steer));
                }
            },
        );
        let agent = subagent(move || {
            let tool = stream.with_messages(|m| {
                m.iter().flat_map(|m| m.parts.iter()).rev().find_map(|p| match p {
                    crate::contract::ChatcnPart::Tool(t) => {
                        t.input.as_ref().and_then(|i| i.get("path")).and_then(|v| v.as_str()).map(str::to_owned)
                    }
                    _ => None,
                })
            });
            let done = stream.is_done();
            SubagentProps::new("Coding agent", if done { SubagentStatus::Done } else { SubagentStatus::Running })
                .activity(tool.map(|p| format!("Editing {p}")))
                .tool_count(Some(2))
        });
        let live = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .width(672.0)
            .child(agent)
            .child(queued_messages().items(queue))
            .child(
                div()
                    .height(48.0)
                    .padding_x(16.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .radius(move || c.get().radius.lg)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .child(
                        text("Add to the queue while the agent works…")
                            .text_size(14.0)
                            .text_color(move || c.get().fg_subtle),
                    ),
            );
        let states = div()
            .display(Display::Flex)
            .align_items(Align::Start)
            .gap(24.0)
            .child(
                div().width(552.0).child(queued_messages().default_items(vec![
                    QueuedMessage::new("s1", "Keep the old /api/runs route for one release and log a deprecation warning.")
                        .mode(QueueMode::Steer)
                        .status(QueueStatus::Sending),
                    QueuedMessage::new("s2", "Rename RunsHeaderSkeleton to RunsHeaderFallback.").status(QueueStatus::Failed),
                    QueuedMessage::new(
                        "s3",
                        "When you are done, write a short summary of what changed and why for the PR description. \
                         Mention the 4.1 s to 0.6 s first paint improvement and the removed waterfall.",
                    ),
                ])
                .on_retry(|_: String| {})),
            )
            .child(div().width(320.0).child(queued_messages().default_items(vec![
                QueuedMessage::new("n1", "Use pnpm, not npm.").mode(QueueMode::Steer),
                QueuedMessage::new("n2", "Then run the e2e suite."),
            ])));
        page_frame(
            "Queued messages",
            "Messages typed while the agent works, in a visible queue: send after this run or steer now, edit in \
             place, reorder, remove with undo.",
            [example("Queue and steer", live), example("Delivery states", states)],
        )
    })
    .into_element()
}

/// Waiting, the steering message delivered, an undo, the run done.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(Duration::from_millis(300));
    s.frame("three queued")?;
    s.wait(Duration::from_millis(2_000));
    s.frame("steering delivered")?;
    crate::gallery::click_named(s, "queued-remove")?;
    s.frame("removed with undo")?;
    s.wait(Duration::from_millis(2_500));
    s.frame("run done")?;
    Ok(())
}
