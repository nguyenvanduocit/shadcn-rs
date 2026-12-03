//! Export menu: copy, download, print and share a conversation; the Markdown it writes; its states.

use std::time::Duration;

use gui::clock;
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use super::stack;
use crate::conversation::{ExportFormat, ExportOptions, export_menu, to_markdown};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;
use crate::{ChatcnMessage, ChatcnPart, Role};

/// A short thread with reasoning and a tool call.
pub(crate) fn thread() -> Vec<ChatcnMessage> {
    let mut tool = crate::contract::ToolPart::new("t1", "edit_file");
    tool.state = crate::ToolState::OutputAvailable;
    tool.input = Some(serde_json::json!({ "path": "src/queue/webhooks.ts" }));
    vec![
        ChatcnMessage::new("m1", Role::User).part(ChatcnPart::text("Retry failed webhooks with backoff.")),
        ChatcnMessage::new("m2", Role::Assistant)
            .part(ChatcnPart::reasoning(
                "Deliveries fail in bursts, so the delay should grow.",
            ))
            .part(ChatcnPart::Tool(Box::new(tool)))
            .part(ChatcnPart::text(
                "Done: three attempts at 10 s, 20 s and 40 s, then the dead letter table.",
            )),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let last = Signal::new(String::new());
        let demo = stack(8.0)
            .child(
                export_menu(thread())
                    .title("Webhook retries")
                    .on_create_link(|job| {
                        let _t = clock::after(Duration::from_millis(600), move || {
                            job.resolve("https://chat.example.com/s/4f2a")
                        });
                    })
                    .on_export(move |f, content| last.set(format!("{f:?}: {} characters", content.len()))),
            )
            .child(
                gui::text_bound(move || last.get())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        let markdown = stack(0.0).width(560.0).child(
            gui::text(to_markdown(
                &thread(),
                &ExportOptions::default().title(Some("Webhook retries".to_owned())),
            ))
            .font_family(move || c.mono())
            .text_size(12.0)
            .text_color(move || c.get().fg_muted),
        );
        let states = gui::div()
            .display(Display::Flex)
            .gap(12.0)
            .child(export_menu(thread()).on_create_link(|job| {
                let _t = clock::after(Duration::from_millis(400), move || job.fail());
            }))
            .child(export_menu(Vec::new()))
            .child(
                export_menu(thread())
                    .formats(vec![ExportFormat::Markdown, ExportFormat::Json])
                    .reasoning_toggle(false)
                    .trigger(
                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconSm)
                            .named("export-menu-icon-trigger")
                            .aria_label("Export".to_owned())
                            .child(gui::icon(gui::Icon::Download)),
                    ),
            );
        page_frame(
            "Export menu",
            "Export or share a conversation: copy or download Markdown or JSON, print, or copy a share link.",
            [
                example("Export a conversation", demo),
                example("Markdown output", markdown),
                example("States: a failing link, an empty conversation, an icon trigger", states),
            ],
        )
    })
    .into_element()
}

/// Open the menu.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("closed")?;
    crate::gallery::click_named(s, "export-menu-trigger")?;
    s.wait(Duration::from_millis(300));
    s.frame("open")?;
    Ok(())
}
