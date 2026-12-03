//! Slash menu: the `/` popup for commands and skills, grouped by category (skills under Skills), with
//! descriptions, decorative shortcuts and a footer naming the active command's arguments or what its template does.
//! Keys and positioning are the mention menu's ([`MentionMenuHandle`]): ArrowDown/ArrowUp and Ctrl+N/Ctrl+P move,
//! looping; Enter or Tab picks; Escape closes and keeps the typed slash as text.
//!
//! [`slash_argument_hint`] is the ghost hint that follows an inserted command: hidden from readers, never part of the
//! value.

use std::rc::Rc;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, Icon, div, text, text_bound};

use super::mention_menu::{ListLook, MentionMenuHandle, MenuAction, MenuRow, MenuSide, fuzzy, list, wire};
use crate::theme::use_chatcn;

/// Whether a command is a command or a skill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SlashKind {
    /// A command: grouped by its category.
    #[default]
    Command,
    /// A skill: grouped under Skills.
    Skill,
}

/// A slash command.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SlashCommand {
    /// Its name, without the slash.
    pub name: String,
    /// What it does.
    pub description: String,
    /// Its group heading ("Code").
    pub category: Option<String>,
    /// A command or a skill.
    pub kind: SlashKind,
    /// Ghost text after insertion: `<pr-number> [--strict]`.
    pub argument_hint: Option<String>,
    /// Expands into text with `{{variables}}` instead of a chip.
    pub template: Option<String>,
    /// Runs on pick without inserting anything (`/clear`).
    pub immediate: bool,
    /// Keys shown in the row (`["⌘", "K"]`).
    pub shortcut: Vec<String>,
    /// An icon before the name.
    pub icon: Option<Icon>,
    /// Shown but not pickable.
    pub disabled: bool,
    /// Why it cannot be picked.
    pub disabled_reason: Option<String>,
}

impl SlashCommand {
    /// A command `name` that does `description`.
    #[must_use]
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            ..Self::default()
        }
    }

    setters!(
        category: Option<String>,
        kind: SlashKind,
        argument_hint: Option<String>,
        template: Option<String>,
        immediate: bool,
        shortcut: Vec<String>,
        icon: Option<Icon>,
        disabled: bool,
        disabled_reason: Option<String>,
    );

    /// The heading it is listed under.
    #[must_use]
    pub fn heading(&self) -> String {
        match self.kind {
            SlashKind::Skill => "Skills".to_owned(),
            SlashKind::Command => self.category.clone().unwrap_or_else(|| "Commands".to_owned()),
        }
    }

    /// The footer's line for it: its usage, what its template does, or nothing.
    #[must_use]
    pub fn usage(&self) -> Option<String> {
        match (&self.argument_hint, &self.template, self.immediate) {
            (Some(hint), _, _) => Some(format!("/{} {hint}", self.name)),
            (None, Some(t), _) => Some(format!("Expands to: {t}")),
            (None, None, true) => Some(format!("/{} runs at once", self.name)),
            _ => None,
        }
    }
}

/// The command rows for `commands` under `query`: recent first while it is empty, else ranked by match.
pub(crate) fn slash_rows(commands: &[SlashCommand], query: &str, recent: &[String], limit: usize) -> Vec<MenuRow> {
    let row = |c: &SlashCommand, group: String, hits: Vec<usize>| MenuRow {
        id: c.name.clone(),
        group,
        label: c.name.clone(),
        hits,
        detail: Some(c.description.clone()),
        icon: c.icon,
        slash: true,
        shortcut: c.shortcut.clone(),
        disabled: c.disabled,
        reason: c.disabled_reason.clone(),
    };
    let q = query.trim();
    let mut out: Vec<MenuRow> = Vec::new();
    if q.is_empty() {
        for name in recent {
            if let Some(c) = commands.iter().find(|c| c.name == *name) {
                out.push(row(c, "Recent".to_owned(), Vec::new()));
            }
        }
        for c in commands {
            if !out.iter().any(|r| r.id == c.name) {
                out.push(row(c, c.heading(), Vec::new()));
            }
        }
    } else {
        let mut found: Vec<(u32, usize, &SlashCommand, Vec<usize>)> = commands
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match fuzzy(&c.name, q) {
                Some((s, h)) => Some((s.saturating_add(10), i, c, h)),
                // A description matches only as typed: most commands' prose holds most letters.
                None => c
                    .description
                    .to_lowercase()
                    .contains(&q.to_lowercase())
                    .then(|| (1, i, c, Vec::new())),
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        out = found.into_iter().map(|(_, _, c, h)| row(c, c.heading(), h)).collect();
    }
    let mut order: Vec<String> = Vec::new();
    for r in &out {
        if !order.contains(&r.group) {
            order.push(r.group.clone());
        }
    }
    let mut grouped: Vec<MenuRow> = Vec::with_capacity(out.len());
    for g in &order {
        grouped.extend(out.iter().filter(|r| r.group == *g).cloned());
    }
    grouped.truncate(limit);
    grouped
}

/// What the slash menu lists and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct SlashMenuProps {
    /// The commands: a value or a closure.
    pub commands: Value<Vec<SlashCommand>>,
    /// The text typed after the `/`: a value or a closure.
    pub query: Value<String>,
    /// Open: a value or a closure.
    pub open: Value<bool>,
    /// Command names shown first while the query is empty.
    pub recent: Value<Vec<String>>,
    /// The footer with the active command's arguments or what its template does.
    pub show_usage: bool,
    /// The most rows shown.
    pub limit: usize,
    /// Its width.
    pub width: f32,
    /// Its greatest height.
    pub max_height: f32,
    /// The second line of the no-matches state.
    pub empty_hint: Option<String>,
    /// Open against its parent (the caret's box) instead of in place.
    pub anchored: bool,
    /// Which side of its parent it opens on.
    pub side: MenuSide,
    /// The keys and active row, shared with the input.
    pub handle: Option<MentionMenuHandle>,
    /// Called with the picked command.
    pub on_select: Option<Callback<SlashCommand>>,
    /// Escape calls it with `false`.
    pub on_open_change: Option<Callback<bool>>,
    /// Hears the active row's name.
    pub on_active_change: Option<Callback<Option<String>>>,
}

impl Default for SlashMenuProps {
    fn default() -> Self {
        Self {
            commands: Value::Fixed(Vec::new()),
            query: Value::Fixed(String::new()),
            open: Value::Fixed(true),
            recent: Value::Fixed(Vec::new()),
            show_usage: true,
            limit: 50,
            width: 400.0,
            max_height: 320.0,
            empty_hint: None,
            anchored: false,
            side: MenuSide::Auto,
            handle: None,
            on_select: None,
            on_open_change: None,
            on_active_change: None,
        }
    }
}

impl SlashMenuProps {
    setters!(
        show_usage: bool,
        limit: usize,
        width: f32,
        max_height: f32,
        empty_hint: Option<String>,
        anchored: bool,
        side: MenuSide,
        handle: Option<MentionMenuHandle>,
    );

    /// Set [`commands`](Self::commands): a value or a closure.
    #[must_use]
    pub fn commands<M>(mut self, commands: impl IntoValue<Vec<SlashCommand>, M>) -> Self {
        self.commands = commands.into_value();
        self
    }

    /// Set [`query`](Self::query): a value or a closure.
    #[must_use]
    pub fn query<M>(mut self, query: impl IntoValue<String, M>) -> Self {
        self.query = query.into_value();
        self
    }

    /// Set [`open`](Self::open): a value or a closure.
    #[must_use]
    pub fn open<M>(mut self, open: impl IntoValue<bool, M>) -> Self {
        self.open = open.into_value();
        self
    }

    /// Set [`recent`](Self::recent): a value or a closure.
    #[must_use]
    pub fn recent<M>(mut self, recent: impl IntoValue<Vec<String>, M>) -> Self {
        self.recent = recent.into_value();
        self
    }

    /// Set [`on_select`](Self::on_select).
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(SlashCommand) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }

    /// Set [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(Callback::new(f));
        self
    }

    /// Set [`on_active_change`](Self::on_active_change).
    #[must_use]
    pub fn on_active_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_active_change = Some(Callback::new(f));
        self
    }
}

/// A slash menu. Names: `slash-menu`, its rows `menu-item`, its footer `slash-menu-usage`.
#[must_use]
pub fn slash_menu(props: SlashMenuProps) -> Element {
    once::component(move || {
        let handle = props.handle.unwrap_or_else(MentionMenuHandle::new);
        let props = Rc::new(props);
        let open = props.open.clone();
        show(
            move || crate::read(&open),
            move || {
                let c = use_chatcn();
                let p = Rc::clone(&props);
                let source = Rc::clone(&props);
                wire(
                    handle,
                    move || {
                        let q = crate::read(&p.query);
                        let rows = slash_rows(&crate::read(&p.commands), &q, &crate::read(&p.recent), p.limit);
                        (q, rows)
                    },
                    move |action| match action {
                        MenuAction::Pick(name) => {
                            let cmd = gui::untrack(|| crate::read(&source.commands))
                                .into_iter()
                                .find(|c| c.name == name);
                            if let (Some(cmd), Some(f)) = (cmd, &source.on_select) {
                                let _ = f.call(cmd);
                            }
                        }
                        MenuAction::Close => {
                            if let Some(f) = &source.on_open_change {
                                let _ = f.call(false);
                            }
                        }
                    },
                    props.on_active_change.clone(),
                );
                let cmds = props.commands.clone();
                let usage = move || {
                    let name = handle.active()?;
                    crate::read(&cmds).into_iter().find(|c| c.name == name)?.usage()
                };
                let shown = usage.clone();
                let footer = props.show_usage.then(|| {
                    div()
                        .named("slash-menu-usage")
                        .aria_hidden(true)
                        .display(move || {
                            if shown().is_some() {
                                Display::Flex
                            } else {
                                Display::None
                            }
                        })
                        .flex_shrink(0.0)
                        .padding_x(12.0)
                        .padding_y(8.0)
                        .border_top(1.0)
                        .border_color(move || c.get().border)
                        .font_family(c.mono())
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .child(text_bound(move || usage().unwrap_or_default()).truncate(true))
                        .into_element()
                });
                list(
                    handle,
                    ListLook {
                        name: "slash-menu",
                        label: "Commands",
                        width: props.width,
                        max_height: props.max_height,
                        query: props.query.clone(),
                        loading: Value::Fixed(false),
                        empty_hint: props.empty_hint.clone(),
                        anchored: props.anchored,
                        side: props.side,
                    },
                    footer,
                )
            },
        )
    })
    .into_element()
}

/// The ghost hint after an inserted command (`<pr-number> [--strict]`): hidden from readers, never in the value.
#[must_use]
pub fn slash_argument_hint(hint: impl Into<String>) -> gui::Text {
    let c = use_chatcn();
    text(hint.into())
        .named("slash-argument-hint")
        .aria_hidden(true)
        .font_family(c.mono())
        .text_size(13.0)
        .text_color(move || c.get().fg_subtle)
}
