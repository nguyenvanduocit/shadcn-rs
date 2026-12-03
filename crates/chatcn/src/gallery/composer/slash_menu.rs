//! Slash menu: commands and skills by category with the active command's usage, the ghost argument hint, and its
//! states (a query, skills with icons, a locked command, no matches).

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Icon, Role, Scenario, ScenarioError, Signal, TextField, div, text, text_bound, text_input};

use crate::composer::{MentionMenuHandle, SlashCommand, SlashKind, SlashMenuProps, slash_argument_hint, slash_menu};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The demo's commands.
#[must_use]
pub fn commands() -> Vec<SlashCommand> {
    let code = Some("Code".to_owned());
    vec![
        SlashCommand::new("review", "Review the current diff or a pull request")
            .category(code.clone())
            .argument_hint(Some("<pr-number> [--strict]".to_owned())),
        SlashCommand::new("test", "Run tests and fix what fails").category(code.clone()),
        SlashCommand::new("init", "Write an AGENTS.md for this repository").category(code.clone()),
        SlashCommand::new("refactor", "Restructure code without changing behavior").category(code),
        SlashCommand::new("bug", "Investigate a regression")
            .category(Some("Prompts".to_owned()))
            .template(Some("Investigate {{symptom}} in {{area}}.".to_owned())),
        SlashCommand::new("resume", "Pick up the last background run").category(Some("Session".to_owned())),
        SlashCommand::new("clear", "Start a new conversation")
            .category(Some("Session".to_owned()))
            .immediate(true)
            .shortcut(vec!["\u{2318}".to_owned(), "K".to_owned()]),
        SlashCommand::new("changelog", "Write release notes from merged pull requests")
            .kind(SlashKind::Skill)
            .icon(Some(Icon::Sparkles)),
        SlashCommand::new("research", "Search the web and cite sources")
            .kind(SlashKind::Skill)
            .icon(Some(Icon::Telescope)),
        SlashCommand::new("deploy", "Ship to production")
            .category(Some("Code".to_owned()))
            .disabled(true)
            .disabled_reason(Some("Needs deploy access".to_owned())),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let field = TextField::new("");
        let handle = MentionMenuHandle::new();
        let picked = Signal::new(String::from("Pick a command."));
        let filter = text_input(&field)
            .named("slash-menu-filter")
            .aria_label("Filter commands".to_owned())
            .role(Role::ComboBox)
            .aria_expanded(true)
            .controls(handle.list_node())
            .active_descendant(move || handle.active_node())
            .aria_auto_complete(gui::AutoComplete::List)
            .placeholder("/ Filter commands\u{2026}")
            .width(pct(100.0))
            .height(40.0)
            .padding_x(12.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_size(14.0)
            .text_color(move || c.get().fg)
            .on_key_down(move |ev| handle.key(ev));
        let demo = div()
            .named("slash-menu-demo")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .max_width(450.0)
            .child(filter)
            .child(slash_menu(
                SlashMenuProps::default()
                    .commands(commands())
                    .recent(vec!["review".to_owned()])
                    .query(move || field.text().trim_start_matches('/').to_owned())
                    .handle(Some(handle))
                    .width(450.0)
                    .on_select(move |cmd| picked.set(format!("Picked /{}", cmd.name)))
                    .on_open_change(move |_| field.set_text("")),
            ))
            .child(
                text_bound(move || picked.get())
                    .named("slash-menu-picked")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        let hint = div()
            .display(Display::Flex)
            .align_items(Align::Baseline)
            .gap(6.0)
            .text_size(15.0)
            .child(text("/review").font_weight(500))
            .child(slash_argument_hint("<pr-number> [--strict]"));
        let state = |caption: &'static str, props: SlashMenuProps| {
            example(
                caption,
                div()
                    .display(Display::Flex)
                    .child(slash_menu(props.commands(commands()))),
            )
        };
        page_frame(
            "Slash menu",
            "The / popup for commands and skills: categories, descriptions, shortcuts, the active command's arguments, \
             and a ghost argument hint after insertion.",
            [
                example("Commands", demo),
                example("Argument hint", hint),
                state("Query \u{201c}re\u{201d}", SlashMenuProps::default().query("re")),
                state("A locked command", SlashMenuProps::default().query("dep")),
                state("No matches", SlashMenuProps::default().query("zzz")),
            ],
        )
    })
    .into_element()
}

/// Filter to `te`, move, pick.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "slash-menu-filter")?;
    s.type_text("/re");
    s.settle()?;
    s.frame("filtered")?;
    s.press(gui::NamedKey::ArrowDown, gui::Modifiers::default());
    s.settle()?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.frame("picked")?;
    Ok(())
}
