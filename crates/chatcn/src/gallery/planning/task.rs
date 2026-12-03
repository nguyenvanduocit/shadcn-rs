//! Task: rows of a release run. The test suite runs live on a scripted stream (its timer ticks, then its check
//! draws), beside every other status; the failed build opens its details with Retry.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};
use serde_json::json;
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::gallery::{example, page_frame};
use crate::planning::{TaskProps, TaskStatus, task};
use crate::stream::{ChatcnStream, Script, script as run};

/// The run the live row plays: the test suite runs for 2.6 s.
#[must_use]
pub fn test_run() -> Script {
    run()
        .assistant()
        .tool_call("run_tests")
        .input(json!({ "command": "pnpm test --filter web" }))
        .wait(Duration::from_millis(2_600))
        .output(json!({ "passed": 48 }))
        .build()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(test_run());
        let live = move || {
            let state = stream.tool("call-1").map(|t| t.display_state());
            TaskProps::new("Run the test suite", state.map_or(TaskStatus::Pending, TaskStatus::from))
                .active_title(Some("Running the test suite".to_owned()))
                .detail(Some("pnpm test --filter web".to_owned()))
        };
        let failure = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(6.0)
            .child(text(
                "Type error in app/runs/page.tsx: Property cursor does not exist on type RunsQuery. Regenerate the types \
                 with pnpm db:types, then build again.",
            ))
            .child(
                div().margin_left(-8.0).child(
                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                        .named("task-retry")
                        .icon_start(gui::icon(gui::Icon::RotateCcw))
                        .child("Retry")
                        .on_click(move |_| stream.start()),
                ),
            );
        let rows = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(560.0)
            .child(task(
                TaskProps::new("Install dependencies", TaskStatus::Done)
                    .detail(Some("pnpm install".to_owned()))
                    .duration(Some(Duration::from_millis(8_400))),
            ))
            .child(
                task(
                    TaskProps::new("Run the migrations", TaskStatus::Done)
                        .detail(Some("drizzle-kit migrate".to_owned()))
                        .duration(Some(Duration::from_millis(2_300))),
                )
                .details(text("Applied 2 migrations: 0041_runs_cursor, 0042_runs_index.")),
            )
            .child(task(live))
            .child(
                task(TaskProps::new("Build the docs", TaskStatus::Failed).detail(Some("pnpm build --filter docs".to_owned())))
                    .details(failure),
            )
            .child(task(
                TaskProps::new("Deploy to production", TaskStatus::Blocked).detail(Some("waiting on review".to_owned())),
            ))
            .child(task(TaskProps::new("Upload source maps", TaskStatus::Skipped)))
            .child(task(TaskProps::new("Post the release notes", TaskStatus::Pending)))
            .child(task(TaskProps::new("Notify the team", TaskStatus::Cancelled)));
        page_frame(
            "Task",
            "A single row of work: status, title, mono detail, a live timer that becomes a duration, details on demand.",
            [example(
                "Done with a duration, running live on a stream, failed with details, blocked, skipped, pending",
                rows,
            )],
        )
    })
    .into_element()
}

/// The suite runs (its timer counts), then finishes and draws its check.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("running")?;
    s.wait(Duration::from_millis(1_200));
    s.frame("one second in")?;
    s.wait(Duration::from_millis(1_600));
    s.frame("done")?;
    crate::gallery::click_named(s, "task-retry")?;
    s.frame("again")?;
    Ok(())
}
