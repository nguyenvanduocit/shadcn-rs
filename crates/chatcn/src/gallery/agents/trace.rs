//! Trace: an agent run on one rail (reasoning, a group of reads, a web search, an edit that asks for approval and a
//! shell command), every step state, and steps with details.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError, div, text};
use serde_json::json;
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::agents::{
    Attempt, ReasoningProps, ReasoningState, ToolCallProps, ToolCallVariant, ToolRenderers, TraceGroupProps,
    TraceStatus, TraceStepProps, reasoning, render_tool_part, trace, trace_group, trace_item, trace_step,
};
use crate::contract::{ChatcnPart, Decision};
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, Script, script as run};

/// The run the first demo plays.
#[must_use]
pub fn agent_run() -> Script {
    run()
        .user("The runs page shows nothing until everything loads. Fix it.")
        .assistant()
        .reasoning("**Finding what blocks the route**\nThe layout awaits the projects before the loading boundary can show.")
        .tool_call("web_search")
        .input(json!({ "query": "next.js loading.tsx not showing await in layout" }))
        .output(json!({ "results": [
            { "url": "https://nextjs.org/docs/app/api-reference/file-conventions/loading", "title": "loading.js file convention" },
            { "url": "https://react.dev/reference/react/use", "title": "use, React reference" }
        ] }))
        .tool_call("edit_file")
        .stream_input(json!({
            "path": "src/app/runs/layout.tsx",
            "old_string": "  const projects = await getProjects()",
            "new_string": "  const projects = getProjects()"
        }))
        .await_approval("edit")
        .reason("Stop awaiting the projects in the layout.")
        .output(json!({ "ok": true }))
        .tool_call("bash")
        .input(json!({ "command": "pnpm test --filter web" }))
        .wait(Duration::from_millis(1_500))
        .output(json!({ "stdout": "Test Files  12 passed (12)\n     Tests  48 passed (48)", "exit_code": 0 }))
        .text("The layout no longer awaits the projects, so loading.tsx shows at once.")
        .build()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(agent_run());
        let renderers = ToolRenderers::all();
        let reasoning_part = move || {
            stream.with_messages(|m| {
                m.iter()
                    .flat_map(|m| m.parts.iter())
                    .find(|p| matches!(p, ChatcnPart::Reasoning { .. }))
                    .cloned()
            })
        };
        let tool = move |id: &'static str| {
            let renderers = renderers.clone();
            render_tool_part(
                move || {
                    ToolCallProps::from_part(&stream.tool(id).unwrap_or_default())
                        .variant(ToolCallVariant::Inline)
                        .on_approve(move |a, scope| {
                            let _ = stream.resolve(&a, Decision::approve(scope));
                        })
                        .on_deny(move |a, note| {
                            let _ = stream.resolve(&a, Decision::deny(note));
                        })
                },
                &renderers,
            )
        };
        let live = stack(560.0, 0.0)
            .child(trace_item(reasoning(move || {
                reasoning_part().map_or_else(
                    || ReasoningProps::new("", ReasoningState::Streaming),
                    |p| ReasoningProps::from_part(&p),
                )
            })))
            .child(
                trace()
                    .child(trace_group(TraceGroupProps::new(TraceStatus::Done, "Read 3 files").duration(Some(Duration::from_millis(3_200))), || {
                        Vec::from(["src/app/runs/layout.tsx", "src/app/runs/page.tsx", "src/lib/projects.ts"].map(|p| {
                            trace_step(
                                TraceStepProps::new(TraceStatus::Done, "Read")
                                    .detail(Some(p.to_owned()))
                                    .icon(Some(Icon::FileText)),
                            )
                        }))
                    }))
                    .child(trace_item(tool("call-1")))
                    .child(trace_item(tool("call-2")))
                    .child(trace_item(tool("call-3")).connector(false)),
            )
            .child(div().padding_top(8.0).child(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("trace-replay")
                    .child("Replay")
                    .on_click(move |_| stream.start()),
            ));
        let states = [
            (TraceStatus::Done, "Read", "src/app/runs/page.tsx"),
            (TraceStatus::Running, "Edit", "src/lib/runs.ts"),
            (TraceStatus::ApprovalResponded, "Run", "pnpm build --filter web"),
            (TraceStatus::Retrying, "Fetch", "registry.npmjs.org/react"),
            (TraceStatus::ApprovalRequested, "Edit", "next.config.ts"),
            (TraceStatus::Error, "Fetch", "api.tallyline.app/v2/runs"),
            (TraceStatus::Denied, "Delete", ".env.local"),
            (TraceStatus::Cancelled, "Deploy", "preview, tallyline-web"),
            (TraceStatus::Skipped, "Lint", "no changed files"),
            (TraceStatus::Pending, "Run", "pnpm test --filter web"),
        ];
        let every = div().width(560.0).child(trace().children(states.map(|(s, label, detail)| {
            trace_step(
                TraceStepProps::new(s, label)
                    .detail(Some(detail.to_owned()))
                    .icon(Some(Icon::FileText))
                    .duration((s == TraceStatus::Done).then(|| Duration::from_millis(84)))
                    .attempt(Some(Attempt::new(2, Some(3)))),
            )
        })));
        let steps = div().width(560.0).child(
            trace()
                .child(
                    trace_step(
                        TraceStepProps::new(TraceStatus::Done, "Planned")
                            .detail(Some("3 changes".to_owned()))
                            .icon(Some(Icon::ListChecks))
                            .duration(Some(Duration::from_millis(2_100))),
                    )
                    .default_open(true)
                    .details(|| {
                        stack(480.0, 6.0).text_size(13.0).children([
                            text("1. Stop awaiting getProjects() in the runs layout."),
                            text("2. Wrap RunsHeader in its own Suspense boundary."),
                            text("3. Add a header skeleton that matches the final height."),
                        ])
                    }),
                )
                .child(trace_step(
                    TraceStepProps::new(TraceStatus::Done, "Read")
                        .detail(Some("src/app/runs/layout.tsx".to_owned()))
                        .icon(Some(Icon::FileText))
                        .duration(Some(Duration::from_millis(96))),
                ))
                .child(
                    trace_step(
                        TraceStepProps::new(TraceStatus::Error, "Fetch")
                            .detail(Some("api.tallyline.app/v2/projects".to_owned())),
                    )
                    .details(|| {
                        text("Request timed out after 10 s. Check that API_URL points at a running server, then retry.")
                            .text_size(13.0)
                    }),
                ),
        );
        page_frame(
            "Trace",
            "Every agent step on one rail: a status glyph, a label, a mono detail and the time, with expandable details.",
            [
                example("Agent run", live),
                example("Every state", every),
                example("Expandable steps", steps),
            ],
        )
    })
    .into_element()
}

/// The run reasons, searches, asks to edit (allowed), and runs the tests.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("reasoning")?;
    for _ in 0..60 {
        if crate::gallery::center_of(s, "tool-call-allow").is_ok() {
            break;
        }
        s.wait(Duration::from_millis(200));
    }
    s.frame("waiting for approval")?;
    crate::gallery::click_named(s, "tool-call-allow")?;
    s.wait(Duration::from_secs(4));
    s.frame("done")?;
    Ok(())
}
