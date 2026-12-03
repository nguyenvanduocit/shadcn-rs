//! Persona picker: a furniture shop's workspace with five agents. `@led` switches to the finance agent and the
//! question goes to Ledger; the picker from the toolbar shows each agent's model and tools.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError, Signal, div, text_bound};

use crate::composer::{Persona, PersonaPickerProps, PersonaTool, SendStatus, ToolAccess, persona_picker};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The shop's agents; Assistant is the default.
#[must_use]
pub fn personas() -> Vec<Persona> {
    vec![
        Persona::new("general", "Assistant")
            .role(Some("General help".to_owned()))
            .description(Some(
                "Answers anything about the shop and hands off to the others.".to_owned(),
            ))
            .model(Some("claude-sonnet-5-5".to_owned()))
            .tools(vec![PersonaTool::new("Search docs").icon(Some(Icon::Search))]),
        Persona::new("ledger", "Ledger")
            .role(Some("Finance analyst".to_owned()))
            .description(Some("Reads the books: margins, refunds, cash flow.".to_owned()))
            .model(Some("claude-opus-5-5".to_owned()))
            .tools(vec![
                PersonaTool::new("Read ledger").icon(Some(Icon::BookOpen)),
                PersonaTool::new("Issue refund")
                    .icon(Some(Icon::CreditCard))
                    .access(ToolAccess::Asks),
            ]),
        Persona::new("stock", "Stockroom")
            .role(Some("Inventory".to_owned()))
            .model(Some("claude-haiku-5".to_owned()))
            .tools(vec![PersonaTool::new("Count stock").icon(Some(Icon::Archive))]),
        Persona::new("care", "Care")
            .role(Some("Customer support".to_owned()))
            .model(Some("claude-sonnet-5-5".to_owned()))
            .tools(vec![
                PersonaTool::new("Send email")
                    .icon(Some(Icon::Mail))
                    .access(ToolAccess::Asks),
            ]),
        Persona::new("studio", "Studio")
            .role(Some("Product copy".to_owned()))
            .model(Some("claude-sonnet-5-5".to_owned())),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let last = Signal::new(String::new());
        let demo = div()
            .width(600.0)
            .padding_top(220.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(persona_picker(PersonaPickerProps::new(personas()).on_submit(
                move |s| last.set(format!("Sent to {}: {}", s.persona, s.text)),
            )))
            .child(
                text_bound(move || last.get())
                    .named("persona-picker-sent")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        let states = div()
            .width(600.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(persona_picker(PersonaPickerProps::new(personas())).default_value("ledger"))
            .child(persona_picker(
                PersonaPickerProps::new(personas()).status(SendStatus::Streaming),
            ))
            .child(persona_picker(PersonaPickerProps::new(personas()).disabled(true)));
        page_frame(
            "Persona picker",
            "Choose which agent answers: @ mentions, a searchable picker, and each agent's model and tools.",
            [example("Persona picker", demo), example("States", states)],
        )
    })
    .into_element()
}

/// `@led` opens the list filtered, Enter picks Ledger, then a question is sent; the picker from the toolbar.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("default")?;
    crate::gallery::click_named(s, "prompt-input-textarea")?;
    s.type_text("@led");
    s.settle()?;
    s.frame("inline")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.type_text("What was our refund rate in May?");
    s.settle()?;
    s.frame("ledger")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    crate::gallery::click_named(s, "persona-picker-trigger")?;
    s.wait(std::time::Duration::from_millis(250));
    s.frame("picker")?;
    Ok(())
}
