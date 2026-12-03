//! Todo list: the agent's todos arrive as TodoWrite calls on a scripted stream; one finishes every second or so,
//! the count updates in place and each check draws itself. Beside it, every status in both variants, the folded
//! list pinned above a composer, and the empty and loading states.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use serde_json::json;

use crate::Json;
use crate::gallery::{example, page_frame};
use crate::planning::{TaskStatus, TodoItem, TodoListProps, TodoListVariant, todo_list};
use crate::stream::{ChatcnStream, Script, script as run};

const TODOS: [(&str, &str); 5] = [
    ("Read the runs layout", "Reading the runs layout"),
    ("Add RunsHeaderSkeleton", "Adding RunsHeaderSkeleton"),
    (
        "Stream the header in its own boundary",
        "Streaming the header in its own boundary",
    ),
    ("Run the tests", "Running the tests"),
    ("Check the first paint", "Checking the first paint"),
];

/// The TodoWrite input with the first `done` todos done and the next one in progress.
fn todo_write(done: usize) -> Json {
    let todos: Vec<Json> = TODOS
        .iter()
        .enumerate()
        .map(|(at, (content, active))| {
            let status = match at.cmp(&done) {
                std::cmp::Ordering::Less => "completed",
                std::cmp::Ordering::Equal => "in_progress",
                std::cmp::Ordering::Greater => "pending",
            };
            json!({ "id": format!("t{at}"), "content": content, "activeForm": active, "status": status })
        })
        .collect();
    json!({ "todos": todos })
}

/// The run: the agent writes its todos, then updates them as each one finishes.
#[must_use]
pub fn todo_run() -> Script {
    (0..=TODOS.len())
        .fold(run().assistant(), |b, done| {
            b.wait(Duration::from_millis(if done == 0 { 300 } else { 1_100 }))
                .tool_call("todo_write")
                .input(todo_write(done))
                .output(json!("ok"))
        })
        .build()
}

/// The todos of the stream's last TodoWrite call (tracked).
pub fn latest_todos(stream: ChatcnStream) -> Vec<TodoItem> {
    stream.with_messages(|m| {
        m.iter()
            .flat_map(|m| m.tools())
            .filter(|t| t.name == "todo_write")
            .filter_map(|t| t.input.as_ref())
            .last()
            .map(TodoItem::from_todo_write)
            .unwrap_or_default()
    })
}

/// Every status, in the order the variants demo shows them.
fn every_status() -> Vec<TodoItem> {
    vec![
        TodoItem::new("a", "Read the billing webhook handler", TaskStatus::Done),
        TodoItem::new("b", "Verify the Stripe signature first", TaskStatus::Done),
        TodoItem::new("c", "Make invoice.paid idempotent", TaskStatus::InProgress)
            .active_title(Some("Making invoice.paid idempotent".to_owned())),
        TodoItem::new("d", "Backfill missing invoices", TaskStatus::Blocked)
            .detail(Some("Needs STRIPE_SECRET_KEY for the staging account.".to_owned())),
        TodoItem::new("e", "Remove the legacy webhook route", TaskStatus::Skipped),
        TodoItem::new("f", "Add replay tests", TaskStatus::Pending),
        TodoItem::new("g", "Deploy to staging", TaskStatus::Failed).detail(Some(
            "Build failed: run pnpm build locally and fix the type error in route.ts.".to_owned(),
        )),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(todo_run());
        let live = div().width(440.0).child(todo_list(move || {
            TodoListProps::new(latest_todos(stream)).loading(stream.with_messages(|m| m.is_empty()))
        }));
        let variants = div()
            .display(Display::Flex)
            .gap(24.0)
            .align_items(Align::Start)
            .child(
                div()
                    .width(420.0)
                    .child(todo_list(TodoListProps::new(every_status()).on_retry(|_| ()))),
            )
            .child(
                div().width(420.0).child(todo_list(
                    TodoListProps::new(every_status())
                        .title(Some("Webhook hardening".to_owned()))
                        .variant(TodoListVariant::Compact)
                        .on_retry(|_| ()),
                )),
            );
        let pinned = div()
            .width(560.0)
            .child(todo_list(move || TodoListProps::new(latest_todos(stream)).collapsible(true)).default_open(false));
        let empty = div()
            .display(Display::Flex)
            .gap(24.0)
            .align_items(Align::Start)
            .child(div().width(420.0).child(todo_list(TodoListProps::default())))
            .child(
                div().width(420.0).child(todo_list(
                    TodoListProps::new(vec![TodoItem::new("a", "Read the failing test", TaskStatus::Pending)])
                        .loading(true),
                )),
            );
        page_frame(
            "Todo list",
            "The agent's checklist with a live count, a hairline progress rail and a check that draws itself.",
            [
                example("Live todos", live),
                example("Card and compact", variants),
                example("Pinned above the composer", pinned),
                example("Empty and loading", empty),
            ],
        )
    })
    .into_element()
}

/// The todos arrive, then finish one by one; the pinned list unfolds.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("writing")?;
    s.wait(Duration::from_millis(600));
    s.frame("first todo running")?;
    s.wait(Duration::from_millis(2_400));
    s.frame("two done")?;
    crate::gallery::click_named(s, "todo-list-chevron")?;
    s.frame("pinned list unfolded")?;
    s.wait(Duration::from_millis(4_000));
    s.frame("all done")?;
    Ok(())
}
