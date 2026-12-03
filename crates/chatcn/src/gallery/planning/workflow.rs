//! Workflow: an issue-to-pull-request workflow runs on a scripted stream, one tool call per node, so statuses move
//! along the graph and the active edge flows toward the running node; then a research workflow to pan, zoom and
//! select, with a failed branch and a labelled edge.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, span, text_spans};
use serde_json::json;

use crate::gallery::{example, page_frame};
use crate::planning::{TaskStatus, WorkflowEdge, WorkflowNode, WorkflowProps, workflow};
use crate::stream::{ChatcnStream, Script, script as run};
use crate::use_chatcn;

/// The nodes of the run, in the order the stream calls them: id, label, detail, tool.
const STEPS: [(&str, &str, &str); 5] = [
    ("triage", "Triage issue", "Haiku 5.5"),
    ("repro", "Reproduce", "run_command"),
    ("search", "Search code", "search_code"),
    ("fix", "Write the fix", "Sonnet 5.5"),
    ("pr", "Open pull request", "github.pulls"),
];

/// The run: a tool call per node, each taking its time.
#[must_use]
pub fn issue_run() -> Script {
    let mut s = run().assistant();
    for (id, _, _) in STEPS {
        s = s
            .tool_call(id)
            .input(json!({ "node": id }))
            .wait(Duration::from_millis(1_200))
            .output(json!({ "ok": true }));
    }
    s.build()
}

fn edges(pairs: &[(&str, &str)]) -> Vec<WorkflowEdge> {
    pairs.iter().map(|(a, b)| WorkflowEdge::new(*a, *b)).collect()
}

/// The graph as the run has it now: a node's status is its tool call's.
#[must_use]
pub fn live(stream: ChatcnStream) -> WorkflowProps {
    let nodes = STEPS
        .iter()
        .enumerate()
        .map(|(at, (id, label, detail))| {
            let call = stream.tool(&format!("call-{}", at.saturating_add(1)));
            let status = call
                .as_ref()
                .map_or(TaskStatus::Pending, |t| TaskStatus::from(t.display_state()));
            let meta = (status == TaskStatus::Done).then(|| "1.2 s".to_owned());
            WorkflowNode::new(*id, *label)
                .detail(Some((*detail).to_owned()))
                .status(status)
                .meta(meta)
        })
        .collect();
    WorkflowProps::new(
        nodes,
        edges(&[
            ("triage", "repro"),
            ("triage", "search"),
            ("repro", "fix"),
            ("search", "fix"),
            ("fix", "pr"),
        ]),
    )
    .node_width(160.0)
    .label("Issue to pull request".to_owned())
}

fn research() -> WorkflowProps {
    let node = |id: &str, label: &str, detail: &str, status: TaskStatus, meta: Option<&str>| {
        WorkflowNode::new(id, label)
            .detail(Some(detail.to_owned()))
            .status(status)
            .meta(meta.map(str::to_owned))
    };
    let mut e = edges(&[
        ("plan", "web"),
        ("plan", "docs"),
        ("plan", "papers"),
        ("web", "synth"),
        ("docs", "synth"),
        ("synth", "check"),
        ("check", "report"),
    ]);
    e.push(WorkflowEdge::new("papers", "synth").label(Some("skipped".to_owned())));
    WorkflowProps::new(
        vec![
            node("plan", "Plan", "claude-opus-5-5", TaskStatus::Done, Some("4.2 s")),
            node("web", "Web research", "web_search", TaskStatus::Done, Some("18 s")),
            node("docs", "Internal docs", "search_docs", TaskStatus::Done, Some("6.1 s")),
            node("papers", "Papers", "arxiv.search", TaskStatus::Failed, None),
            node(
                "synth",
                "Synthesize",
                "claude-sonnet-5-5",
                TaskStatus::InProgress,
                Some("27 s"),
            ),
            node("check", "Check citations", "web_fetch", TaskStatus::Pending, None),
            node("report", "Write report", "artifact", TaskStatus::Pending, None),
        ],
        e,
    )
    .interactive(true)
    .height(320.0)
    .node_width(160.0)
    .label("Research workflow".to_owned())
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let stream = ChatcnStream::play(issue_run());
        let selected: Signal<Option<String>> = Signal::new(Some("synth".to_owned()));
        let labels = research();
        let footer = text_spans(move || {
            let name = selected
                .get()
                .and_then(|id| labels.nodes.iter().find(|n| n.id == id).map(|n| n.label.clone()));
            match name {
                Some(n) => vec![
                    span("Selected: "),
                    span(n).font_weight(500).text_color(c.get().fg),
                    span(". Drag or scroll to pan, zoom with the buttons."),
                ],
                None => vec![span("Nothing selected. Drag or scroll to pan, zoom with the buttons.")],
            }
        })
        .named("workflow-selection")
        .padding_x(16.0)
        .padding_y(12.0)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted);
        let interactive = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(workflow(research()).selected(selected))
            .child(footer);
        page_frame(
            "Workflow",
            "A node graph of an agent workflow with live status, rounded edges and keyboard-focusable nodes.",
            [
                example("Live workflow", workflow(move || live(stream))),
                example("Pan, zoom and select", interactive),
            ],
        )
    })
    .into_element()
}

/// Triage, the branches, the fix running, done; then a zoom.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(Duration::from_millis(300));
    s.frame("triage running")?;
    s.wait(Duration::from_millis(3_600));
    s.frame("fix running")?;
    s.wait(Duration::from_millis(2_600));
    s.frame("done")?;
    crate::gallery::click_named(s, "workflow-zoom-in")?;
    s.frame("zoomed in")?;
    Ok(())
}
