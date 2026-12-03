//! Subagent: an Explore agent works through a scripted stream; its one-line HUD crossfades to each tool call it
//! makes, and its trace lists them. Beside it, nested agents on one rail and every status.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use serde_json::json;

use crate::Json;
use crate::contract::{ToolDisplayState, ToolPart};
use crate::gallery::{example, page_frame};
use crate::planning::{SubagentProps, SubagentStatus, SubagentStep, TaskStatus, subagent};
use crate::stream::{ChatcnStream, Script, script as run};

/// The Explore agent's run: three reads and a search.
#[must_use]
pub fn explore_run() -> Script {
    [
        ("read_file", json!({ "path": "src/app/runs/layout.tsx" })),
        ("search_code", json!({ "query": "getProjects(" })),
        ("read_file", json!({ "path": "src/lib/projects.ts" })),
        ("read_file", json!({ "path": "src/app/runs/page.tsx" })),
    ]
    .into_iter()
    .fold(
        run().assistant().wait(Duration::from_millis(500)),
        |b, (name, input)| {
            b.tool_call(name)
                .input(input)
                .wait(Duration::from_millis(900))
                .output(json!("ok"))
        },
    )
    .text("The layout awaits getProjects() before rendering anything.")
    .build()
}

/// A tool call as a step: "Read" and its path, "Searched" and its query.
fn step_of(t: &ToolPart) -> SubagentStep {
    let input = t.input.clone().unwrap_or(Json::Null);
    let (verb, key) = if t.name.contains("search") {
        ("Searched", "query")
    } else {
        ("Read", "path")
    };
    SubagentStep::new(t.tool_call_id.clone(), verb, TaskStatus::from(t.display_state()))
        .detail(input.get(key).and_then(Json::as_str).map(str::to_owned))
}

/// The HUD line for the call in progress: "Reading src/app/runs/layout.tsx".
fn activity_of(t: &ToolPart) -> String {
    let step = step_of(t);
    let verb = if step.label == "Searched" {
        "Searching for"
    } else {
        "Reading"
    };
    format!("{verb} {}", step.detail.unwrap_or_default())
}

/// The live subagent: its status, HUD, steps and tool count from the stream.
fn live(stream: ChatcnStream) -> SubagentProps {
    let tools: Vec<ToolPart> = stream.with_messages(|m| m.iter().flat_map(|m| m.tools().cloned()).collect());
    let done = stream.is_done();
    let current = tools.iter().rev().find(|t| t.display_state().is_running());
    let status = match (done, tools.is_empty()) {
        (true, _) => SubagentStatus::Done,
        (false, true) => SubagentStatus::Spawning,
        (false, false) => SubagentStatus::Running,
    };
    SubagentProps::new("Explore agent", status)
        .task(Some("Find what blocks the first paint of /runs.".to_owned()))
        .activity(current.map(activity_of).or_else(|| tools.last().map(activity_of)))
        .steps(tools.iter().map(step_of).collect())
        .tool_count(Some(
            tools
                .iter()
                .filter(|t| t.display_state() != ToolDisplayState::InputStreaming)
                .count(),
        ))
        .summary(done.then(|| "The layout awaits getProjects() before rendering anything.".to_owned()))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(explore_run());
        let demo = div()
            .width(560.0)
            .child(subagent(move || live(stream)).default_open(true));
        let done = |id: &str, verb: &str, detail: &str| {
            SubagentStep::new(id, verb, TaskStatus::Done).detail(Some(detail.to_owned()))
        };
        let nested = div().width(560.0).child(
            subagent(
                SubagentProps::new("Research lead", SubagentStatus::Done)
                    .task(Some("Compare how Next.js and Remix stream nested layouts.".to_owned()))
                    .summary(Some(
                        "Both stream nested boundaries. Next.js needs a Suspense boundary per slow segment; Remix \
                         defers per loader with defer() and Await."
                            .to_owned(),
                    ))
                    .tool_count(Some(14))
                    .duration(Some(Duration::from_secs(48))),
            )
            .default_open(true)
            .child(
                subagent(
                    SubagentProps::new("Next.js agent", SubagentStatus::Done)
                        .task(Some("Read the Next.js 16 docs on loading.tsx and Suspense.".to_owned()))
                        .steps(vec![
                            done("a", "Searched", "next.js 16 loading.tsx streaming"),
                            done(
                                "b",
                                "Read",
                                "nextjs.org/docs/app/api-reference/file-conventions/loading",
                            ),
                        ])
                        .summary(Some(
                            "loading.tsx wraps the segment in Suspense; awaiting in a layout blocks every child."
                                .to_owned(),
                        ))
                        .tool_count(Some(6))
                        .duration(Some(Duration::from_secs(21))),
                )
                .default_open(true),
            )
            .child(subagent(
                SubagentProps::new("Remix agent", SubagentStatus::Done)
                    .summary(Some(
                        "defer() returns promises from a loader; Await renders each.".to_owned(),
                    ))
                    .tool_count(Some(5))
                    .duration(Some(Duration::from_secs(19))),
            )),
        );
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(560.0)
            .child(subagent(SubagentProps::new("Test agent", SubagentStatus::Spawning)))
            .child(subagent(
                SubagentProps::new("Coding agent", SubagentStatus::Running)
                    .activity(Some("Editing src/app/runs/header-skeleton.tsx".to_owned()))
                    .tool_count(Some(3)),
            ))
            .child(subagent(
                SubagentProps::new("Deploy agent", SubagentStatus::Waiting)
                    .activity(Some("Needs approval to run vercel deploy --prod".to_owned()))
                    .task(Some("Ship the runs page fix to production.".to_owned())),
            ))
            .child(subagent(
                SubagentProps::new("Explore agent", SubagentStatus::Done)
                    .summary(Some(
                        "The layout awaits getProjects() before rendering anything.".to_owned(),
                    ))
                    .tool_count(Some(4))
                    .duration(Some(Duration::from_secs(12))),
            ))
            .child(subagent(
                SubagentProps::new("Lint agent", SubagentStatus::Failed)
                    .error(Some(
                        "eslint exited with code 2: the config imports a plugin that is not installed.".to_owned(),
                    ))
                    .tool_count(Some(1))
                    .on_retry(|| ()),
            ))
            .child(subagent(
                SubagentProps::new("Docs agent", SubagentStatus::Cancelled)
                    .activity(Some("Stopped by you".to_owned()))
                    .tool_count(Some(2)),
            ));
        page_frame(
            "Subagent",
            "A subagent folded to one line that says what it is doing right now; expand it for its trace and result.",
            [
                example("Live HUD", demo),
                example("Nested agents", nested),
                example("Every state", states),
            ],
        )
    })
    .into_element()
}

/// The HUD moves from call to call, then settles on the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("starting")?;
    s.wait(Duration::from_millis(800));
    s.frame("reading the layout")?;
    s.wait(Duration::from_millis(1_400));
    s.frame("searching")?;
    s.wait(Duration::from_millis(4_000));
    s.frame("done")?;
    Ok(())
}
