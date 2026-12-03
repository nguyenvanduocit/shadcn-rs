//! Steer input: an agent moves a billing page to the new design system; a message steers it mid run and another
//! queues for after. Then idle, a live run, a draft to steer, queue first, messages waiting, long content, disabled.

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Model, Scenario, ScenarioError, Signal, div, text};

use crate::composer::{PromptInputProps, SteerInputProps, steer_input};
use crate::gallery::{example, page_frame};
use crate::planning::{QueueMode, QueueStatus, QueuedMessage};
use crate::theme::use_chatcn;

/// One state with its caption above it.
fn state(caption: &'static str, child: impl IntoElement) -> Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .width(672.0)
        .child(
            text(caption)
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || c.get().fg_subtle),
        )
        .child(child)
}

fn live(activity: &str, meta: &str) -> SteerInputProps {
    SteerInputProps::default()
        .running(true)
        .activity(activity.to_owned())
        .meta(meta.to_owned())
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let queue = Signal::new(Vec::<QueuedMessage>::new());
        let next = Signal::new(0_u32);
        let step = |words: &'static str, now: bool| {
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(12.0)
                .padding_x(10.0)
                .text_size(13.0)
                .text_color(move || if now { c.get().fg } else { c.get().fg_muted })
                .child(
                    div()
                        .size(6.0)
                        .radius(3.0)
                        .background(move || if now { c.get().fg } else { c.get().fg_faint }),
                )
                .child(text(words))
        };
        let demo = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .width(672.0)
            .child(step("Reading app/billing/page.tsx", false))
            .child(step("Editing app/billing/invoice-table.tsx", true))
            .child(
                steer_input(
                    live("Editing app/billing/invoice-table.tsx", "0 m 04 s")
                        .input(PromptInputProps::default().on_stop(|| {}))
                        .on_submit(move |sent| {
                            if let Some(mode) = sent.mode {
                                let n = next.get_untracked().saturating_add(1);
                                next.set(n);
                                queue.update(|q| q.push(QueuedMessage::new(format!("m{n}"), sent.text).mode(mode)));
                            }
                        }),
                )
                .queue(Model::bind(queue)),
            )
            .child(
                text("Enter steers the live run. Option Enter queues for after it.")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        let waiting = vec![
            QueuedMessage::new("a", "Use the plan names from the pricing page, not the internal codes")
                .mode(QueueMode::Steer)
                .status(QueueStatus::Sending),
            QueuedMessage::new(
                "b",
                "When it passes, write the changelog entry for the billing release notes",
            ),
        ];
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(28.0)
            .child(state(
                "Idle, an ordinary composer",
                steer_input(
                    SteerInputProps::default().input(PromptInputProps::default().placeholder("Ask anything\u{2026}")),
                ),
            ))
            .child(state(
                "A run is live, nothing typed yet",
                steer_input(live("Editing app/billing/invoice-table.tsx", "1 m 12 s")),
            ))
            .child(state(
                "A draft ready to steer",
                steer_input(live("Editing app/billing/invoice-table.tsx", "1 m 14 s"))
                    .default_value("Keep the old invoice columns, finance exports them every month"),
            ))
            .child(state(
                "Queue first, Steer on Option Enter",
                steer_input(live("Running pnpm test billing", "3 m 02 s").default_mode(QueueMode::AfterRun))
                    .default_value("Then open a draft PR and ask Ilse for review"),
            ))
            .child(state(
                "Messages waiting, one going in at the next step",
                steer_input(live("Running pnpm typecheck", "4 m 40 s")).default_queue(waiting),
            ))
            .child(state(
                "A long activity line and a long draft",
                steer_input(
                    live(
                        "Editing app/(dashboard)/settings/billing/components/subscription/invoice-history-table.tsx",
                        "12 m 08 s",
                    )
                    .activity_chars(84),
                )
                .default_value(
                    "Before you touch the export button: the CSV goes to the finance team's month end script, which \
                     expects the column order date, invoice number, customer, net, tax, gross. Keep that order and \
                     keep the header names exactly as they are today, even where the new design system would rename \
                     them.",
                ),
            ))
            .child(state(
                "Disabled",
                steer_input(
                    live("Editing app/billing/invoice-table.tsx", "1 m 12 s")
                        .input(PromptInputProps::default().disabled(true)),
                ),
            ));
        page_frame(
            "Steer input",
            "The composer for an agent that works in steps: steer it at the next step, or queue for after the run.",
            [example("A billing page migration", demo), example("States", states)],
        )
    })
    .into_element()
}

/// Steer a message in, then queue one with Alt+Enter.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "prompt-input-textarea")?;
    s.type_text("Keep the old invoice columns, finance exports them every month");
    s.settle()?;
    s.frame("draft")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.type_text("Then open a draft PR");
    s.settle()?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default().alt(true));
    s.settle()?;
    s.frame("queued")?;
    Ok(())
}
