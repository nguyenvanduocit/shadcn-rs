//! CLI composer: a terminal style composer for coding agents. A prompt glyph, history on Up and Down, Ctrl+R reverse
//! search, and slash commands that Tab completes, over [`prompt_input`] (IME-safe Enter, Shift+Enter, paste, Stop in
//! the send footprint).
//!
//! Up on the first line walks back through what was sent, Down on the last line walks forward, and the unsent draft
//! comes back past the newest line. Ctrl+R opens a search line above the text: typing finds the newest matching line
//! with the query marked and a count; Ctrl+R again goes further back; Enter, Right or Left takes it; Escape or Ctrl+G
//! leaves and the draft is untouched. The field keeps focus and value throughout; the match is shown in the search
//! line (not drawn over the field), said politely as it changes, and "No match" when nothing fits. A `/` at the start
//! lists the commands in one aligned column: Up and Down move, Tab completes, Enter runs a command that takes no
//! arguments (and completes one that does), Escape closes the list. While the list is open the field names the
//! highlighted option as its active descendant. Sent lines are parsed: a known command arrives as `{ name, args }`.
//!
//! Nothing animates. Uncontrolled, sent lines are appended to the history (a repeat of the last line is not).

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::{
    Bind, Callback, Div, Element, Key, KeyEvent, Live, Model, NamedKey, NodeRef, Role, Signal, TextField, div, text,
    text_bound,
};

use super::prompt_input::{PromptEditor, PromptInputHandle, PromptInputProps, prompt_input, prompt_input_submit};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A slash command.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CliCommand {
    /// Its name, without the slash (`model`).
    pub name: String,
    /// What it does.
    pub description: String,
    /// Its arguments' shape (`<name>`): it takes arguments.
    pub args: Option<String>,
}

impl CliCommand {
    /// `/name`, doing `description`.
    #[must_use]
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            args: None,
        }
    }

    setters!(args: Option<String>);
}

/// A known command as sent.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CliCommandCall {
    /// Its name.
    pub name: String,
    /// What followed it, trimmed.
    pub args: String,
}

/// What a send carries.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CliSubmit {
    /// The line as typed.
    pub text: String,
    /// The command, when the line starts with a known one.
    pub command: Option<CliCommandCall>,
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CliComposerLabels {
    /// The placeholder.
    pub placeholder: String,
    /// The hint after the arrows.
    pub history: String,
    /// The hint after Ctrl R, and before the query in the search line.
    pub search: String,
    /// The hint after the slash.
    pub commands: String,
    /// Said and shown when nothing matches.
    pub no_match: String,
    /// Between a match's place and the count (`1 of 3`).
    pub of: String,
    /// The command list's name.
    pub list: String,
}

impl Default for CliComposerLabels {
    fn default() -> Self {
        Self {
            placeholder: "Ask, or type / for commands\u{2026}".to_owned(),
            history: "History".to_owned(),
            search: "Search".to_owned(),
            commands: "Commands".to_owned(),
            no_match: "No match".to_owned(),
            of: "of".to_owned(),
            list: "Commands".to_owned(),
        }
    }
}

/// What the CLI composer shows and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct CliComposerProps {
    /// The composer: status, disabled, `on_stop` and the rest (its placeholder is the labels'; its `on_submit` is
    /// not used: sends go to [`on_submit`](Self::on_submit)).
    pub input: PromptInputProps,
    /// The slash commands, in order.
    pub commands: Vec<CliCommand>,
    /// The line above the input: the working directory, the branch, anything short; empty for none.
    pub context: Vec<String>,
    /// The prompt glyph.
    pub glyph: String,
    /// Drop the key hints under the composer.
    pub hide_hints: bool,
    /// Every string.
    pub labels: CliComposerLabels,
    /// Called with the line and its command.
    pub on_submit: Option<Callback<CliSubmit>>,
}

impl Default for CliComposerProps {
    fn default() -> Self {
        Self {
            input: PromptInputProps::default(),
            commands: Vec::new(),
            context: Vec::new(),
            glyph: "\u{203a}".to_owned(),
            hide_hints: false,
            labels: CliComposerLabels::default(),
            on_submit: None,
        }
    }
}

impl CliComposerProps {
    setters!(
        input: PromptInputProps,
        commands: Vec<CliCommand>,
        context: Vec<String>,
        glyph: String,
        hide_hints: bool,
        labels: CliComposerLabels,
    );

    /// Set [`on_submit`](Self::on_submit).
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(CliSubmit) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }
}

/// A CLI composer being built.
#[must_use]
pub struct CliComposer {
    props: CliComposerProps,
    history: Bind<Vec<String>>,
    text: Option<Model<String>>,
    default_text: String,
    auto_focus: bool,
}

/// A terminal style composer.
pub fn cli_composer(props: CliComposerProps) -> CliComposer {
    CliComposer {
        props,
        history: Bind::default_value(Vec::new()),
        text: None,
        default_text: String::new(),
        auto_focus: false,
    }
}

impl CliComposer {
    /// Focus the editor when the composer mounts.
    pub(crate) fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    /// The history (oldest first) is the caller's, both ways.
    pub fn history(mut self, history: impl Into<Model<Vec<String>>>) -> Self {
        self.history = self.history.with_model(history);
        self
    }

    /// The history starts as `history` (oldest first), kept by the element.
    pub fn default_history(mut self, history: Vec<String>) -> Self {
        self.history = self.history.with_default(history);
        self
    }

    /// Hears the history after a send appends to it.
    pub fn on_history_change(mut self, f: impl Into<Callback<Vec<String>>>) -> Self {
        self.history = self.history.on_change(f);
        self
    }

    /// The draft is the caller's, both ways.
    pub fn model(mut self, text: impl Into<Model<String>>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// The draft starts as `text`.
    pub fn default_value(mut self, text: impl Into<String>) -> Self {
        self.default_text = text.into();
        self
    }
}

/// `line` parsed against `commands`: the command when it starts with a known one.
#[must_use]
pub fn parse_command(line: &str, commands: &[CliCommand]) -> Option<CliCommandCall> {
    let rest = line.trim_start().strip_prefix('/')?;
    let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    commands.iter().find(|c| c.name == name).map(|c| CliCommandCall {
        name: c.name.clone(),
        args: args.trim().to_owned(),
    })
}

/// A reverse search: its query and how many matches back it is.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Find {
    query: String,
    skip: usize,
}

/// What the parts share. `Clone`.
#[derive(Clone)]
struct Cli {
    c: ChatcnHandle,
    props: Rc<CliComposerProps>,
    field: TextField,
    history: once::UseModel<Vec<String>>,
    /// Where Up and Down are in the history; none at the draft.
    walk: Signal<Option<usize>>,
    /// The draft while walking.
    kept: Signal<String>,
    find: Signal<Option<Find>>,
    /// The highlighted command among those listed.
    active: Signal<usize>,
    /// Escape closed the list for this slash.
    dismissed: Signal<bool>,
    rows: Rc<Vec<NodeRef>>,
    list: NodeRef,
}

impl Cli {
    fn lines(&self) -> Vec<String> {
        self.history.get().unwrap_or_default()
    }

    /// The listed commands' places in `commands` (tracked).
    fn listed(&self) -> Vec<usize> {
        if self.dismissed.get() {
            return Vec::new();
        }
        let t = self.field.text();
        let Some(q) = t.strip_prefix('/') else {
            return Vec::new();
        };
        if q.contains(char::is_whitespace) {
            return Vec::new();
        }
        let q = q.to_lowercase();
        self.props
            .commands
            .iter()
            .enumerate()
            .filter(|(_, c)| c.name.to_lowercase().starts_with(&q))
            .map(|(i, _)| i)
            .collect()
    }

    fn active_command(&self) -> Option<usize> {
        let listed = self.listed();
        let at = self.active.get().checked_rem(listed.len())?;
        listed.get(at).copied()
    }

    /// The matches of a search, newest first (tracked).
    fn matches(&self, query: &str) -> Vec<String> {
        if query.is_empty() {
            return Vec::new();
        }
        let q = query.to_lowercase();
        self.lines()
            .into_iter()
            .rev()
            .filter(|l| l.to_lowercase().contains(&q))
            .collect()
    }

    /// The shown match and its place and count (tracked).
    fn found(&self) -> Option<(String, usize, usize)> {
        let f = self.find.get()?;
        let all = self.matches(&f.query);
        let n = all.len();
        all.into_iter().nth(f.skip).map(|m| (m, f.skip.saturating_add(1), n))
    }

    /// Put a recalled or completed line in the field; a command line put there does not open the list.
    fn set(&self, text: String) {
        self.dismissed.set(text.starts_with('/'));
        self.field.set_text(text);
    }

    fn walk_back(&self) -> bool {
        let lines = gui::untracked(|| self.lines());
        let Some(last) = lines.len().checked_sub(1) else {
            return false;
        };
        let at = match self.walk.get_untracked() {
            None => {
                self.kept.set(self.field.with_value(str::to_owned));
                last
            }
            Some(i) => i.saturating_sub(1),
        };
        self.walk.set(Some(at));
        if let Some(l) = lines.get(at) {
            self.set(l.clone());
        }
        true
    }

    fn walk_forward(&self) -> bool {
        let Some(i) = self.walk.get_untracked() else {
            return false;
        };
        let lines = gui::untracked(|| self.lines());
        match lines.get(i.saturating_add(1)) {
            Some(l) => {
                self.walk.set(Some(i.saturating_add(1)));
                self.set(l.clone());
            }
            None => {
                self.walk.set(None);
                self.set(self.kept.get_untracked());
            }
        }
        true
    }

    /// Complete the active command; run it when it takes no arguments and `run`.
    fn complete(&self, h: &PromptInputHandle, run: bool) {
        let Some(cmd) = gui::untracked(|| self.active_command()).and_then(|i| self.props.commands.get(i)) else {
            return;
        };
        if cmd.args.is_some() {
            self.set(format!("/{} ", cmd.name));
        } else {
            self.set(format!("/{}", cmd.name));
            if run {
                h.submit();
            }
        }
    }

    /// The search line's keys: everything is taken while it is open.
    fn find_key(&self, f: Find, ev: &KeyEvent) -> bool {
        let m = ev.modifiers;
        let found = || gui::untracked(|| self.found());
        match &ev.key {
            Key::Character(ch) if m.control && ch.eq_ignore_ascii_case("r") => {
                let more = gui::untracked(|| self.matches(&f.query).len()) > f.skip.saturating_add(1);
                if more {
                    self.find.set(Some(Find {
                        skip: f.skip.saturating_add(1),
                        ..f
                    }));
                }
            }
            Key::Character(ch) if m.control && ch.eq_ignore_ascii_case("g") => self.find.set(None),
            Key::Named(NamedKey::Escape) => self.find.set(None),
            Key::Named(NamedKey::Enter | NamedKey::ArrowRight | NamedKey::ArrowLeft) => {
                if let Some((line, _, _)) = found() {
                    self.walk.set(None);
                    self.set(line);
                }
                self.find.set(None);
            }
            Key::Named(NamedKey::Backspace) => {
                let mut q = f.query;
                q.pop();
                self.find.set(Some(Find { query: q, skip: 0 }));
            }
            Key::Named(NamedKey::Tab) => return false,
            Key::Character(_) if !m.control && !m.primary() => {
                let typed = ev.text.clone().unwrap_or_default();
                self.find.set(Some(Find {
                    query: format!("{}{typed}", f.query),
                    skip: 0,
                }));
            }
            _ => {}
        }
        true
    }

    fn key(&self, h: &PromptInputHandle, ev: &KeyEvent) -> bool {
        if let Some(f) = self.find.get_untracked() {
            return self.find_key(f, ev);
        }
        let m = ev.modifiers;
        if let Key::Character(ch) = &ev.key {
            if m.control && !m.alt && ch.eq_ignore_ascii_case("r") {
                self.find.set(Some(Find {
                    query: String::new(),
                    skip: 0,
                }));
                return true;
            }
            return false;
        }
        let Key::Named(key) = &ev.key else {
            return false;
        };
        if m.shift || m.alt || m.control || m.primary() {
            return false;
        }
        let n = gui::untracked(|| self.listed().len());
        if n > 0 {
            match key {
                NamedKey::ArrowDown => self.active.update(|a| {
                    *a = a
                        .checked_rem(n)
                        .unwrap_or(0)
                        .saturating_add(1)
                        .checked_rem(n)
                        .unwrap_or(0);
                }),
                NamedKey::ArrowUp => self.active.update(|a| {
                    *a = a
                        .checked_rem(n)
                        .unwrap_or(0)
                        .checked_sub(1)
                        .unwrap_or(n.saturating_sub(1));
                }),
                NamedKey::Tab => self.complete(h, false),
                NamedKey::Enter => self.complete(h, true),
                NamedKey::Escape => self.dismissed.set(true),
                _ => return false,
            }
            return true;
        }
        let (text, caret) = self
            .field
            .edit
            .with_untracked(|e| (e.text().to_owned(), e.selection().0));
        match key {
            NamedKey::ArrowUp if !text.get(..caret).unwrap_or_default().contains('\n') => self.walk_back(),
            NamedKey::ArrowDown if !text.get(caret..).unwrap_or_default().contains('\n') => self.walk_forward(),
            _ => false,
        }
    }

    /// A send: parse it, keep it in the history, hand it on.
    fn sent(&self, text: String) {
        self.walk.set(None);
        self.find.set(None);
        if !self.history.is_controlled() {
            let lines = self.history.get_untracked().unwrap_or_default();
            if lines.last() != Some(&text) {
                self.history.update(|l| l.push(text.clone()));
            }
        }
        if let Some(f) = &self.props.on_submit {
            let command = parse_command(&text, &self.props.commands);
            let _ = f.call(CliSubmit { text, command });
        }
    }
}

impl IntoElement for CliComposer {
    fn into_element(self) -> Element {
        let Self {
            props,
            history,
            text: text_model,
            default_text,
            auto_focus,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let draft = text_model.clone().unwrap_or_else(|| Model::local(default_text.clone()));
            let field = TextField::new(draft.get_untracked());
            if auto_focus {
                let disabled = props.input.disabled.clone();
                gui::on_mounted(move || {
                    if !crate::read(&disabled) {
                        field.focus.focus();
                    }
                });
            }
            let cli = Cli {
                c,
                props: Rc::new(props.clone()),
                field,
                history: once::use_model(history.clone()),
                walk: Signal::new(None),
                kept: Signal::new(String::new()),
                find: Signal::new(None),
                active: Signal::new(0),
                dismissed: Signal::new(false),
                rows: Rc::new(props.commands.iter().map(|_| NodeRef::new()).collect()),
                list: NodeRef::new(),
            };
            // A new slash query starts at the top; leaving the slash forgets an Escape.
            let watched = cli.clone();
            let _query = gui::watch(
                move || field.text(),
                move |t, _| {
                    watched.active.set(0);
                    if !t.starts_with('/') {
                        watched.dismissed.set(false);
                    }
                },
            );
            let (keys_c, area_c, head_c, shown_c, send_c, glyph_c) = (
                cli.clone(),
                cli.clone(),
                cli.clone(),
                cli.clone(),
                cli.clone(),
                cli.clone(),
            );
            let disabled = props.input.disabled.clone();
            let editor = PromptEditor::default()
                .field(field)
                .keys(move |h, ev| keys_c.key(h, ev))
                .area(move |_, area| {
                    let (open, ctl, act) = (area_c.clone(), area_c.clone(), area_c.clone());
                    area.font_family(area_c.c.mono())
                        .padding_left(34.0)
                        .aria_auto_complete(gui::AutoComplete::List)
                        .aria_expanded(move || Some(!open.listed().is_empty()))
                        .controls(move || {
                            if ctl.listed().is_empty() {
                                Vec::new()
                            } else {
                                vec![ctl.list]
                            }
                        })
                        .active_descendant(move || act.active_command().and_then(|i| act.rows.get(i).copied()))
                })
                .behind(move |b| {
                    let c = glyph_c.c;
                    let off = disabled.clone();
                    div()
                        .position(Position::Absolute)
                        .left(b.pad_x)
                        .top(b.pad_top)
                        .height(b.line)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .font_family(c.mono())
                        .text_size(b.size)
                        .font_weight(600)
                        .text_color(move || {
                            if crate::read(&off) {
                                c.get().fg_faint
                            } else {
                                c.get().fg_muted
                            }
                        })
                        .child(text(glyph_c.props.glyph.clone()))
                });
            let input = prompt_input(
                props
                    .input
                    .clone()
                    .placeholder(props.labels.placeholder.clone())
                    .on_submit(move |p| send_c.sent(p.text)),
            )
            .model(draft)
            .editor(editor)
            .header(
                move || {
                    !shown_c.props.context.is_empty() || !shown_c.listed().is_empty() || shown_c.find.get().is_some()
                },
                move || head(&head_c),
            )
            .tools(div)
            .actions(prompt_input_submit);
            let said_c = cli.clone();
            div()
                .named("cli-composer")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .width(pct(100.0))
                .child(
                    div()
                        .named("cli-composer-said")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || {
                            said_c.find.get().map(|_| match said_c.found() {
                                Some((line, at, n)) => format!("{line}, {at} {} {n}", said_c.props.labels.of),
                                None => said_c.props.labels.no_match.clone(),
                            })
                        })
                        .position(Position::Absolute)
                        .size(0.0),
                )
                .child(input)
                .when(!props.hide_hints, |d| d.child(hints(&cli)))
        })
        .into_element()
    }
}

/// Above the text: the context line, then the command list or the search line.
fn head(cli: &Cli) -> Div {
    let c = cli.c;
    let (list_c, find_c) = (cli.clone(), cli.clone());
    let context = cli.props.context.clone();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .width(pct(100.0))
        .min_width(0.0)
        .when(!context.is_empty(), |d| {
            d.child(
                div()
                    .named("cli-composer-context")
                    .display(Display::Flex)
                    .gap(8.0)
                    .padding_x(8.0)
                    .font_family(c.mono())
                    .text_size(12.0)
                    .children(context.into_iter().enumerate().map(move |(i, part)| {
                        text(part).text_color(move || if i == 0 { c.get().fg_subtle } else { c.get().fg_muted })
                    })),
            )
        })
        .child(show(move || !list_c.listed().is_empty(), {
            let cli = cli.clone();
            move || command_list(&cli)
        }))
        .child(show(move || find_c.find.get().is_some(), {
            let cli = cli.clone();
            move || search_line(&cli)
        }))
}

/// The listed commands in one aligned column.
fn command_list(cli: &Cli) -> Div {
    let c = cli.c;
    let width = cli
        .props
        .commands
        .iter()
        .map(|cmd| {
            let args = cmd.args.as_ref().map_or(0, |a| a.chars().count().saturating_add(1));
            cmd.name.chars().count().saturating_add(args)
        })
        .max()
        .unwrap_or(0);
    let column = chars_wide(width.saturating_add(1)) + 24.0;
    let listed = cli.clone();
    let rows = each(move || listed.listed(), |i: &usize| *i, {
        let cli = cli.clone();
        move |row: gui::component::Row<usize, usize>| {
            let at = row.key();
            let Some(cmd) = cli.props.commands.get(at).cloned() else {
                return div().into_element();
            };
            let on = {
                let cli = cli.clone();
                move || cli.active_command() == Some(at)
            };
            let (bg, sel) = (on.clone(), on);
            div()
                .named("cli-composer-command")
                .node_ref(cli.rows.get(at).copied())
                .role(Role::ListBoxOption)
                .aria_label(format!("/{}", cmd.name))
                .aria_description(cmd.description.clone())
                .aria_selected(move || Some(sel()))
                .display(Display::Flex)
                .align_items(Align::Center)
                .height(28.0)
                .padding_x(8.0)
                .radius(move || c.get().radius.md)
                .background(move || bg().then(|| c.get().fill))
                .text_size(13.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .width(column)
                        .flex_shrink(0.0)
                        .font_family(c.mono())
                        .child(text(format!("/{}", cmd.name)).text_color(move || c.get().fg))
                        .when_some(cmd.args.clone(), |d, a| {
                            d.child(text(a).text_size(12.0).text_color(move || c.get().fg_subtle))
                        }),
                )
                .child(
                    text(cmd.description)
                        .text_color(move || c.get().fg_muted)
                        .min_width(0.0)
                        .truncate(true)
                        .nowrap(true),
                )
                .into_element()
        }
    });
    div()
        .named("cli-composer-commands")
        .node_ref(Some(cli.list))
        .role(Role::ListBox)
        .aria_label(cli.props.labels.list.clone())
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(1.0)
        .child(rows)
}

/// The width of `n` monospace characters at 13 px.
#[expect(clippy::as_conversions, reason = "a character count far below f32's exact range")]
fn chars_wide(n: usize) -> f32 {
    n as f32 * 7.8
}

/// The search line: the query, the match with the query marked, and the count.
fn search_line(cli: &Cli) -> Div {
    let c = cli.c;
    let labels = cli.props.labels.clone();
    let (q_c, parts_c, count_c) = (cli.clone(), cli.clone(), cli.clone());
    let part = move |which: usize| {
        let cli = parts_c.clone();
        move || {
            let query = cli.find.get().map(|f| f.query).unwrap_or_default();
            match cli.found() {
                Some((line, _, _)) => {
                    let lower = line.to_lowercase();
                    let at = lower.find(&query.to_lowercase()).unwrap_or(0);
                    let end = at.saturating_add(query.len()).min(line.len());
                    let pieces = [
                        line.get(..at).unwrap_or_default(),
                        line.get(at..end).unwrap_or_default(),
                        line.get(end..).unwrap_or_default(),
                    ];
                    pieces.get(which).map(|p| (*p).to_owned()).unwrap_or_default()
                }
                None => String::new(),
            }
        }
    };
    let none_c = cli.clone();
    let no_match = labels.no_match.clone();
    div()
        .named("cli-composer-search")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(28.0)
        .padding_x(8.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().fill)
        .font_family(c.mono())
        .text_size(13.0)
        .child(
            text(format!("{}:", labels.search.to_lowercase()))
                .text_color(move || c.get().fg_subtle)
                .flex_shrink(0.0),
        )
        .child(
            text_bound(move || q_c.find.get().map(|f| f.query).unwrap_or_default())
                .named("cli-composer-query")
                .text_color(move || c.get().fg)
                .flex_shrink(0.0),
        )
        .child(
            div()
                .named("cli-composer-match")
                .display(Display::Flex)
                .flex_grow(1.0)
                .min_width(0.0)
                .overflow(Overflow::Hidden)
                .text_color(move || c.get().fg_muted)
                .child(text_bound(part(0)).nowrap(true))
                .child(
                    text_bound(part(1))
                        .nowrap(true)
                        .text_color(move || c.get().fg)
                        .background(move || c.get().accent.opacity(0.35)),
                )
                .child(text_bound(part(2)).nowrap(true).truncate(true).min_width(0.0)),
        )
        .child(
            text_bound(move || match count_c.found() {
                Some((_, at, n)) => format!("{at} {} {n}", count_c.props.labels.of),
                None if none_c.find.get().is_some_and(|f| !f.query.is_empty()) => no_match.clone(),
                None => String::new(),
            })
            .named("cli-composer-count")
            .text_size(12.0)
            .text_color(move || c.get().fg_subtle)
            .flex_shrink(0.0),
        )
}

/// The key hints under the composer.
fn hints(cli: &Cli) -> Div {
    let c = cli.c;
    let labels = &cli.props.labels;
    let key = move |k: &'static str| {
        div()
            .min_width(18.0)
            .height(18.0)
            .padding_x(4.0)
            .radius(4.0)
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .background(move || c.get().fill)
            .text_size(11.0)
            .child(text(k))
    };
    let label = |s: &str| text(s.to_owned()).padding_right(8.0);
    div()
        .named("cli-composer-hints")
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .padding_x(8.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_subtle)
        .child(key("\u{2191}"))
        .child(key("\u{2193}"))
        .child(label(&labels.history))
        .child(key("\u{2303}"))
        .child(key("R"))
        .child(label(&labels.search))
        .child(key("/"))
        .child(label(&labels.commands))
}

#[cfg(test)]
mod tests {
    use super::{CliCommand, parse_command};

    #[test]
    fn a_known_command_is_parsed_with_its_arguments() {
        let cmds = [CliCommand::new("model", "Switch model").args(Some("<name>".to_owned()))];
        let call = parse_command("/model  opus ", &cmds).expect("known");
        assert_eq!((call.name.as_str(), call.args.as_str()), ("model", "opus"));
        assert!(parse_command("/unknown x", &cmds).is_none());
        assert!(parse_command("model opus", &cmds).is_none());
    }
}
