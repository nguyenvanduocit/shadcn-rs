//! CLI composer: a coding agent in an invoicing service (Up walks history, Ctrl+R finds the line about the tax
//! column), then empty with a context line, the command list, one command left, a long draft, running, no context
//! and no hints, disabled.

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, div, text};

use crate::composer::{CliCommand, CliComposerProps, PromptInputProps, SendStatus, cli_composer};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The commands of the examples.
#[must_use]
pub fn commands() -> Vec<CliCommand> {
    vec![
        CliCommand::new("help", "List commands and shortcuts"),
        CliCommand::new("model", "Switch model for this session").args(Some("<name>".to_owned())),
        CliCommand::new("compact", "Summarize the conversation to free context"),
        CliCommand::new("cost", "Tokens and spend for this session"),
        CliCommand::new("clear", "Start over with an empty context"),
        CliCommand::new("review", "Review the working tree before a commit"),
    ]
}

/// The history of the examples, oldest first.
#[must_use]
pub fn history() -> Vec<String> {
    vec![
        "add a tax column to the invoice export".to_owned(),
        "run the export tests".to_owned(),
        "why does the tax column round down on credit notes".to_owned(),
        "/cost".to_owned(),
    ]
}

fn props() -> CliComposerProps {
    CliComposerProps::default()
        .commands(commands())
        .context(vec!["~/code/ledger-api".to_owned(), "main".to_owned()])
}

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

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let demo = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .width(672.0)
            .child(cli_composer(props()).default_history(history()))
            .child(
                text("Up walks history, Ctrl R searches it, / lists commands.")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(28.0)
            .child(state(
                "Empty, with the working directory and branch",
                cli_composer(props()),
            ))
            .child(state(
                "Slash lists commands, Tab completes",
                cli_composer(props()).default_value("/"),
            ))
            .child(state(
                "Filtered to one command",
                cli_composer(props()).default_value("/mo"),
            ))
            .child(state(
                "A long line wraps, Shift Enter adds another",
                cli_composer(props()).default_value(
                    "rename InvoiceExportService to LedgerExportService everywhere, including the queue job names \
                     and the feature flag, then run the export tests\nskip the snapshot tests, they are regenerated \
                     in CI",
                ),
            ))
            .child(state(
                "The agent is running, Stop in the send button",
                cli_composer(props().input(PromptInputProps::default().status(SendStatus::Streaming)))
                    .default_value("also check the PDF export"),
            ))
            .child(state(
                "No context line, no hints",
                cli_composer(CliComposerProps::default().commands(commands()).hide_hints(true)),
            ))
            .child(state(
                "Disabled",
                cli_composer(props().input(PromptInputProps::default().disabled(true))),
            ));
        page_frame(
            "CLI composer",
            "A terminal style composer for coding agents: history on Up and Down, Ctrl R search, slash commands.",
            [
                example("A coding agent in an invoicing service", demo),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Walk back once, then search for the tax line.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "prompt-input-textarea")?;
    s.press(gui::NamedKey::ArrowUp, gui::Modifiers::default());
    s.settle()?;
    s.frame("history")?;
    s.shortcut('r', gui::Modifiers::default().control(true));
    s.settle()?;
    s.type_text("tax");
    s.settle()?;
    s.frame("search")?;
    Ok(())
}
