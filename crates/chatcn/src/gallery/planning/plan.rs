//! Plan: a coding agent streams its plan as a tool call, waits for approval, then works through the steps on the
//! same scripted stream; every state side by side; the editor; and an approval you can answer.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};
use serde_json::json;

use crate::contract::{ApprovalScope, Decision, ToolDisplayState};
use crate::gallery::{example, page_frame};
use crate::planning::{PlanProps, PlanState, PlanStep, TaskStatus, plan};
use crate::stream::{ChatcnStream, Script, script as run};

const STEPS: [&str; 4] = [
    "Find what blocks the first paint of /runs",
    "Stop awaiting getProjects() in the runs layout",
    "Wrap RunsHeader in its own Suspense boundary",
    "Run the tests and the type checker",
];

/// The run: the plan streams in, waits for approval, then one tool call per step.
#[must_use]
pub fn plan_run() -> Script {
    let proposal = run()
        .user("Make /runs paint before the data arrives.")
        .assistant()
        .tick(Duration::from_millis(30))
        .tool_call("propose_plan")
        .stream_input(json!({
            "title": "Make /runs paint before the data arrives",
            "description": "The layout awaits getProjects() before rendering anything. I will stream the header instead.",
            "steps": STEPS.iter().enumerate().map(|(i, s)| json!({ "id": format!("s{i}"), "title": s })).collect::<Vec<_>>(),
        }))
        .await_approval("plan")
        .output(json!("approved"));
    STEPS
        .iter()
        .fold(proposal, |b, _| {
            b.tool_call("work_on_step")
                .input(json!({}))
                .wait(Duration::from_millis(900))
                .output(json!("ok"))
        })
        .build()
}

/// The live plan: the proposal's props, then running on the step calls that follow it.
fn live(stream: ChatcnStream) -> PlanProps {
    let Some(part) = stream.tool("call-1") else {
        return PlanProps::new("", Vec::new(), PlanState::Drafting);
    };
    let mut props = PlanProps::from_tool(&part);
    if props.state == PlanState::Approved {
        let work: Vec<ToolDisplayState> = stream.with_messages(|m| {
            m.iter()
                .flat_map(|m| m.tools())
                .filter(|t| t.name == "work_on_step")
                .map(|t| t.display_state())
                .collect()
        });
        let finished = work.iter().filter(|s| **s == ToolDisplayState::OutputAvailable).count();
        if finished >= props.steps.len() {
            props.state = PlanState::Done;
        } else if !work.is_empty() {
            props.state = PlanState::Running;
            props.current_step_id = props.steps.get(finished).map(|s| s.id.clone());
        }
    }
    props
        .on_approve(move |_| {
            let _ = stream.resolve("plan", Decision::approve(ApprovalScope::Once));
        })
        .on_reject(move |note| {
            let _ = stream.resolve("plan", Decision::deny(note));
        })
}

fn steps() -> Vec<PlanStep> {
    STEPS
        .iter()
        .enumerate()
        .map(|(i, s)| PlanStep::new(format!("s{i}"), *s))
        .collect()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(plan_run());
        let demo = div().width(560.0).child(plan(move || live(stream)));
        let mut failed = steps();
        let marks = [
            TaskStatus::Done,
            TaskStatus::Failed,
            TaskStatus::Blocked,
            TaskStatus::Skipped,
        ];
        for (step, mark) in failed.iter_mut().zip(marks) {
            step.status = Some(mark);
        }
        if let Some(s) = failed.get_mut(1) {
            s.detail = Some("Type check failed: RunsHeader still expects projects, not a promise of them.".to_owned());
        }
        if let Some(s) = failed.get_mut(2) {
            s.detail = Some("Waits on step 2".to_owned());
        }
        let every = [
            PlanProps::new(
                "Make /runs paint before the data arrives",
                steps().into_iter().take(2).collect(),
                PlanState::Drafting,
            ),
            PlanProps::new("Stream the runs layout", steps(), PlanState::AwaitingApproval)
                .on_approve(|_| ())
                .on_reject(|_| ())
                .on_steps_change(|_| ()),
            PlanProps::new("Fix the runs page waterfall", steps(), PlanState::Running)
                .current_step_id(Some("s2".to_owned())),
            PlanProps::new("Speed up the first paint of /runs", steps(), PlanState::Done),
            PlanProps::new("Cache the projects fetch", steps(), PlanState::Rejected)
                .rejected_reason(Some("keep the layout fetch, cache it instead.".to_owned())),
            PlanProps::new("Ship the runs streaming fix", failed, PlanState::Running).on_retry(|_| ()),
        ];
        let states = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .align_items(Align::Start)
            .gap(16.0)
            .width(900.0)
            .children(every.map(|p| div().width(440.0).child(plan(p))));
        let edited = Signal::new(steps());
        let editing = div().width(560.0).child(
            plan(move || {
                PlanProps::new("Fix the flaky runs test", edited.get(), PlanState::AwaitingApproval)
                    .on_approve(|_| ())
                    .on_reject(|_| ())
                    .on_steps_change(move |s| edited.set(s))
            })
            .default_editing(true),
        );
        let answer = Signal::new(PlanState::AwaitingApproval);
        let note = Signal::new(None::<String>);
        let approval = div().width(560.0).child(plan(move || {
            PlanProps::new("Paginate the runs list", steps(), answer.get())
                .description(Some(
                    "Every page load fetches all 3 400 runs. I will cap the query and page through the rest."
                        .to_owned(),
                ))
                .rejected_reason(note.get())
                .on_approve(move |_| answer.set(PlanState::Approved))
                .on_reject(move |n| {
                    note.set(n);
                    answer.set(PlanState::Rejected);
                })
                .on_steps_change(|_| ())
        }));
        page_frame(
            "Plan",
            "The agent's proposed plan, from the first streamed step to the last one done: approve, edit or reject it \
             before anything runs.",
            [
                example("Agent planning", demo),
                example("Every state", states),
                example("Editing", editing),
                example("Approval", approval),
            ],
        )
    })
    .into_element()
}

/// The plan streams in, waits, is approved, and runs step by step.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(Duration::from_millis(500));
    s.frame("drafting")?;
    s.wait(Duration::from_millis(2_000));
    s.frame("awaiting approval")?;
    crate::gallery::click_named(s, "plan-approve")?;
    s.wait(Duration::from_millis(1_500));
    s.frame("running")?;
    s.wait(Duration::from_millis(4_000));
    s.frame("done")?;
    Ok(())
}
