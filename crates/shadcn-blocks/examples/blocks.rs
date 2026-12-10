//! Run with cargo run -p shadcn-blocks --example blocks -- board

use gui::prelude::*;
use gui::{Element, RunOptions, Signal, div, text_bound};
use jiff::civil::Date;
use shadcn_blocks::{Task, TaskPriority as Priority, TaskStatus as Status};

/// musl's allocator serialises every thread on one lock
/// (<https://nickb.dev/blog/default-musl-allocator-considered-harmful-to-performance/>).
#[cfg(target_env = "musl")]
#[global_allocator]
static HEAP: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let board = std::env::args().any(|arg| arg == "board");
    shadcn::run(
        gui::field::app!(),
        "Shadcn blocks",
        move |_events| {
            move || {
                gui::component::once::component(move || {
                    shadcn::install(shadcn::Theme::default(), shadcn::VEGA);
                    let content: Element = if board {
                        shadcn_blocks::datatable_drag_and_drop_04(
                            Signal::new(demo_tasks()),
                            Signal::new(jiff::civil::date(2026, 10, 11)),
                        )
                        .into_element()
                    } else {
                        let selection = Signal::new("");
                        div()
                            .child(shadcn_blocks::features_section_22(
                                move || selection.set("Get started selected"),
                                move || selection.set("Pricing selected"),
                            ))
                            .child(text_bound(move || selection.get().to_owned()))
                            .into_element()
                    };
                    div()
                        .width(pct(100.0))
                        .height(pct(100.0))
                        .padding(20.0)
                        .overflow_y(Overflow::Scroll)
                        .child(content)
                })
                .into_element()
            }
        },
        RunOptions::default(),
    )
}

fn demo_tasks() -> Vec<Task> {
    use Priority::{High, Low, Normal, Urgent};
    use Status::{Done, InProgress, ToDo};

    [
        (101, "Checkout flow redesign", "Ava Brooks", Urgent, ToDo, 9, 5),
        (102, "Team invite email copy", "Jonas Weber", Normal, ToDo, 14, 2),
        (103, "Audit log export API", "Marcus Lee", High, ToDo, 12, 8),
        (104, "Onboarding checklist", "Sofia Marin", Normal, ToDo, 16, 3),
        (105, "Dark mode token audit", "Hana Sato", Low, ToDo, 20, 2),
        (106, "SSO provider setup", "Noor Haddad", High, InProgress, 8, 8),
        (107, "Invoice PDF branding", "Elif Demir", Normal, InProgress, 13, 5),
        (108, "Webhook retry queue", "Leo Grant", Urgent, InProgress, 10, 13),
        (109, "Search relevance tuning", "Yuki Tanaka", Normal, InProgress, 18, 5),
        (110, "Login rate limiting", "Ruth Adeyemi", High, Done, 7, 3),
        (111, "Pricing page A/B test", "Omar Haddad", Low, Done, 4, 2),
        (112, "Status page widget", "Ben Okafor", Normal, Done, 3, 5),
        (113, "Export CSV encoding fix", "Ava Brooks", High, Done, 2, 1),
        (114, "Calendar sync retries", "Jonas Weber", Normal, Done, 1, 3),
    ]
    .into_iter()
    .map(|(id, title, assignee, priority, status, day, effort)| Task {
        id,
        title: title.to_owned(),
        assignee: assignee.to_owned(),
        priority,
        status,
        due: Date::new(2026, 10, day).ok(),
        effort,
    })
    .collect()
}
