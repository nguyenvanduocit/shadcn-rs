//! Rich prompt input: mentions and commands as chips, prompt variables filled with Tab, long pastes as files, an
//! async mention search, and the states.

use std::time::Duration;

use gui::clock::TimerId;
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text, text_bound};

use crate::composer::{
    MentionItem, PromptInputProps, PromptInputVariant, RichPromptInputProps, SendStatus, prompt_input_submit,
    rich_prompt_input, rich_prompt_input_menu_button,
};
use crate::gallery::composer::{mention_menu::items, slash_menu::commands};
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, script as run};
use crate::theme::use_chatcn;

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let reply = run()
            .user("Review")
            .wait(Duration::from_millis(400))
            .assistant()
            .text("Reviewing runs.ts against pagination.ts: the cursor skips rows when two runs share a timestamp.")
            .build();
        let stream = ChatcnStream::new(reply);
        let sent = Signal::new(String::from("Nothing sent yet."));
        let demo = rich_prompt_input(
            RichPromptInputProps::default()
                .prompt(
                    PromptInputProps::default()
                        .status(move || SendStatus::from(stream.status()))
                        .on_stop(move || stream.stop()),
                )
                .mentions(items())
                .recent_mentions(vec!["runs".to_owned(), "reviewer".to_owned()])
                .commands(commands())
                .recent_commands(vec!["review".to_owned()])
                .mention_empty_hint(Some("Mention a file by name or path, or an agent.".to_owned()))
                .on_submit(move |v| {
                    sent.set(format!("Sent: {}", v.text));
                    stream.start();
                }),
        )
        .tools(|| {
            div()
                .display(Display::Flex)
                .gap(4.0)
                .child(rich_prompt_input_menu_button('@'))
                .child(rich_prompt_input_menu_button('/'))
        });
        let demo = div()
            .named("rich-prompt-input-demo")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .margin_top(200.0)
            .child(demo)
            .child(
                text_bound(move || sent.get())
                    .named("rich-prompt-input-sent")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        let variables = rich_prompt_input(RichPromptInputProps::default().commands(commands()))
            .default_value("Investigate {{symptom}} in {{area}} and propose a fix.");
        let paste = rich_prompt_input(
            RichPromptInputProps::default().prompt(
                PromptInputProps::default()
                    .paste_text_as_file_at(Some(400))
                    .on_files(|_, _| {}),
            ),
        );
        // An async search: the latest query wins, the earlier results stay until it lands.
        let found = Signal::new(Vec::<MentionItem>::new());
        let searching = Signal::new(false);
        let timer = Signal::new(None::<TimerId>);
        let search = rich_prompt_input(
            RichPromptInputProps::default()
                .mentions(move || found.get())
                .mentions_loading(move || searching.get())
                .on_mention_query(move |q| {
                    if let Some(t) = timer.get_untracked() {
                        gui::clock::cancel(t);
                    }
                    searching.set(true);
                    let id = gui::clock::after(Duration::from_millis(400), move || {
                        let hits = items()
                            .into_iter()
                            .filter(|m| crate::composer::fuzzy(&m.label, &q).is_some())
                            .collect();
                        found.set(hits);
                        searching.set(false);
                    });
                    timer.set(Some(id));
                }),
        );
        let state = |caption: &'static str, props: PromptInputProps, value: &str| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .min_width(0.0)
                .child(text(caption).text_size(12.0).text_color(move || c.get().fg_subtle))
                .child(
                    rich_prompt_input(RichPromptInputProps::default().prompt(props).mentions(items()))
                        .default_value(value.to_owned())
                        .actions(prompt_input_submit),
                )
        };
        let states = div()
            .display(Display::Grid)
            .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Fr(1.0)])
            .gap(16.0)
            .child(state("Empty", PromptInputProps::default(), ""))
            .child(state(
                "Streaming: Escape stops",
                PromptInputProps::default().status(SendStatus::Streaming),
                "",
            ))
            .child(state(
                "Disabled",
                PromptInputProps::default()
                    .disabled(true)
                    .placeholder("You have reached the hourly limit.".to_owned()),
                "",
            ))
            .child(state(
                "Minimal",
                PromptInputProps::default().variant(PromptInputVariant::Minimal),
                "",
            ));
        page_frame(
            "Rich prompt input",
            "The composer with inline chips for @ mentions and / commands, prompt variables filled with Tab, long \
             pastes as attachments, and a value serialized to text, mentions and commands.",
            [
                example("Rich composer", demo),
                example("Prompt variables", variables),
                example("Paste as attachment", paste),
                example("Async mentions", search),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Mention a file, run a command, send.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "prompt-input-textarea")?;
    s.type_text("Compare @run");
    s.settle()?;
    s.frame("mention menu")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.type_text("/rev");
    s.settle()?;
    s.frame("command menu")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.frame("chips")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.wait(Duration::from_millis(600));
    s.frame("sent")?;
    Ok(())
}
