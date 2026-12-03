//! Mention menu: on a plain text area (the pick goes in as `@path` text), and its states: recent first, a fuzzy
//! query, a locked connector, no matches, and searching.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Role, Scenario, ScenarioError, TextField, div, text_input};

use crate::composer::{InlineChipKind, MentionItem, MentionMenuHandle, MentionMenuProps, mention_menu, trigger_at};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The demo's files, agents, folders and connectors.
#[must_use]
pub fn items() -> Vec<MentionItem> {
    let file = |id: &str, label: &str, dir: &str| {
        MentionItem::new(id, InlineChipKind::File, label)
            .detail(Some(dir.to_owned()))
            .value(Some(format!("{dir}/{label}")))
    };
    vec![
        file("runs", "runs.ts", "src/server"),
        file("runs-test", "runs.test.ts", "tests/server"),
        file("run-table", "run-table.tsx", "src/components"),
        file("pagination", "pagination.ts", "src/lib"),
        MentionItem::new("server", InlineChipKind::Folder, "server")
            .detail(Some("src".to_owned()))
            .value(Some("src/server".to_owned())),
        MentionItem::new("reviewer", InlineChipKind::Agent, "Reviewer")
            .detail(Some("Reads diffs for regressions".to_owned()))
            .value(Some("agent:reviewer".to_owned())),
        MentionItem::new("notion", InlineChipKind::Connector, "Notion")
            .disabled(true)
            .disabled_reason(Some("Connect Notion to mention pages".to_owned())),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let field = TextField::new("Compare ");
        let handle = MentionMenuHandle::new();
        let trigger = move || {
            field.edit.with(|e| {
                if e.has_selection() {
                    None
                } else {
                    trigger_at(e.text(), e.caret, '@')
                }
            })
        };
        // The `@` the menu was closed for with Escape: it stays closed while that trigger lasts.
        let dismissed = crate::composer::trigger_dismissal(trigger);
        let open = move || trigger().is_some_and(|t| dismissed.get() != Some(t.start)) && field.focus.is_focused();
        let menu = mention_menu(
            MentionMenuProps::default()
                .items(items())
                .recent(vec!["runs".to_owned(), "reviewer".to_owned()])
                .query(move || trigger().map(|t| t.query).unwrap_or_default())
                .open(open)
                .anchored(true)
                .handle(Some(handle))
                .empty_hint(Some("Mention a file by name or path, or an agent.".to_owned()))
                .on_open_change(move |o| {
                    if !o {
                        dismissed.set(gui::untrack(trigger).map(|t| t.start));
                    }
                })
                .on_select(move |item| {
                    let Some(t) = gui::untrack(trigger) else { return };
                    field.edit.update(|e| {
                        e.place(t.start, false);
                        let end = t.start.saturating_add(1).saturating_add(t.query.len());
                        e.place(end, true);
                        e.insert(&format!("@{} ", item.inserted()));
                    });
                }),
        );
        let area = text_input(&field)
            .multiline()
            .named("mention-menu-textarea")
            .aria_label("Message".to_owned())
            .role(Role::ComboBox)
            .aria_expanded(move || Some(handle.is_open()))
            .controls(handle.list_node())
            .active_descendant(move || handle.active_node())
            .aria_auto_complete(gui::AutoComplete::List)
            .placeholder("Type @ to mention a file or an agent\u{2026}")
            .width(pct(100.0))
            .min_height(72.0)
            .padding(12.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_size(14.0)
            .text_color(move || c.get().fg)
            .on_key_down(move |ev| handle.key(ev));
        let demo = div()
            .named("mention-menu-demo")
            .position(Position::Relative)
            .margin_top(240.0)
            .max_width(480.0)
            .child(area)
            .child(menu);
        let state = |caption: &'static str, props: MentionMenuProps| {
            example(
                caption,
                div().display(Display::Flex).child(mention_menu(props.items(items()))),
            )
        };
        page_frame(
            "Mention menu",
            "The @ popup for files, folders, symbols, people, agents and connectors: grouped, fuzzy filtered, recent \
             first, keys forwarded from the text you type in.",
            [
                example("On a text area", demo),
                state(
                    "Empty query: recent first",
                    MentionMenuProps::default()
                        .recent(vec!["runs".to_owned(), "reviewer".to_owned()])
                        .max_height(300.0),
                ),
                state(
                    "Fuzzy query \u{201c}rnts\u{201d}",
                    MentionMenuProps::default().query("rnts"),
                ),
                state("Connector that needs access", MentionMenuProps::default().query("no")),
                state(
                    "No matches",
                    MentionMenuProps::default().query("billing").empty_hint(Some(
                        "Mention a file by name or path, or an agent, person or connector.".to_owned(),
                    )),
                ),
                state("Searching", MentionMenuProps::default().query("ser").loading(true)),
            ],
        )
    })
    .into_element()
}

/// Type `@ru`, move down, pick with Enter.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "mention-menu-textarea")?;
    s.type_text("@ru");
    s.settle()?;
    s.frame("open")?;
    s.press(gui::NamedKey::ArrowDown, gui::Modifiers::default());
    s.settle()?;
    s.frame("moved")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.frame("picked")?;
    Ok(())
}
