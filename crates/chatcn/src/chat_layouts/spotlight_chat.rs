//! Spotlight chat: a command bar that answers. Closed, one line with its shortcut. Typing opens a list: the first
//! row asks exactly what was typed, the rest are the actions whose label or keywords match. Asking grows the bar
//! into the answer, whose panel follows the reply's height up to a limit, then scrolls. Escape steps back one level
//! at a time (stop, collapse, clear, close) and the footer always names the next one. Collapsing keeps the thread
//! behind Show answer, so a follow up starts where it left off. Mod K opens or closes the bar.
//!
//! The input is a combobox; the rows are options reached as its active descendant, so focus never leaves it. The bar
//! is a labelled region. Closing hands focus back to the trigger line.

use std::collections::BTreeMap;
use std::rc::Rc;

use gui::component::once::{self, UseModel};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Element, FocusHandle, Icon, Key, KeyEvent, Model, NamedKey, NodeRef, Role, Signal, TextField, div,
    icon, text, text_bound, text_input,
};

use super::core::{Chat, Sender, ThreadParts, call, chat_setters, thread};
use crate::motion;
use crate::theme::use_chatcn;

/// A suggested row.
#[derive(Clone)]
#[non_exhaustive]
pub struct SpotlightAction {
    /// Stable id.
    pub id: String,
    /// What the row says, and what is asked when it has no prompt.
    pub label: String,
    /// What is asked, when it differs from the label.
    pub prompt: Option<String>,
    /// A hint at the row's end.
    pub hint: Option<String>,
    /// More words it matches.
    pub keywords: Vec<String>,
    /// Runs instead of asking.
    pub on_select: Option<Callback<()>>,
}

impl PartialEq for SpotlightAction {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.label == other.label
            && self.prompt == other.prompt
            && self.hint == other.hint
            && self.keywords == other.keywords
    }
}

impl SpotlightAction {
    /// A row `label` with id `id`, asking its label.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            prompt: None,
            hint: None,
            keywords: Vec::new(),
            on_select: None,
        }
    }

    /// What is asked instead of the label.
    pub fn prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    /// A hint at the row's end.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// More words it matches.
    pub fn keywords(mut self, words: Vec<String>) -> Self {
        self.keywords = words;
        self
    }

    /// Runs `f` instead of asking.
    pub fn on_select(mut self, f: impl Fn() + 'static) -> Self {
        self.on_select = Some(Callback::new(move |()| f()));
        self
    }

    /// Whether `query` matches it: every word of the query is in the label or a keyword, ignoring case.
    #[must_use]
    pub fn matches(&self, query: &str) -> bool {
        let hay = format!("{} {}", self.label, self.keywords.join(" ")).to_lowercase();
        query.split_whitespace().all(|w| hay.contains(&w.to_lowercase()))
    }
}

/// What Escape does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EscapeStep {
    /// Stop the answer.
    Stop,
    /// Fold the answer away.
    Collapse,
    /// Clear what was typed.
    Clear,
    /// Close the bar.
    Close,
}

/// What Escape does next, from whether an answer is on its way, whether the answer shows and whether there is text.
#[must_use]
pub fn escape_step(busy: bool, expanded: bool, typed: bool) -> EscapeStep {
    if busy {
        EscapeStep::Stop
    } else if expanded {
        EscapeStep::Collapse
    } else if typed {
        EscapeStep::Clear
    } else {
        EscapeStep::Close
    }
}

/// Every string a spotlight chat says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpotlightChatLabels {
    /// The bar's name.
    pub region: String,
    /// The closed line and the input's placeholder.
    pub placeholder: String,
    /// The shortcut shown on the closed line.
    pub shortcut: String,
    /// The first row: `{query}` is replaced.
    pub ask: String,
    /// The list's name.
    pub list: String,
    /// Show the kept answer.
    pub show_answer: String,
    /// The footer's Escape hint for each step.
    pub esc_stop: String,
    /// Collapse.
    pub esc_collapse: String,
    /// Clear.
    pub esc_clear: String,
    /// Close.
    pub esc_close: String,
    /// Continue in chat.
    pub continue_chat: String,
    /// New question.
    pub new_chat: String,
    /// Try again.
    pub try_again: String,
    /// The follow ups' heading.
    pub follow_ups: String,
}

impl Default for SpotlightChatLabels {
    fn default() -> Self {
        Self {
            region: "Ask".to_owned(),
            placeholder: "Ask anything\u{2026}".to_owned(),
            shortcut: if cfg!(target_os = "macos") {
                "\u{2318}K"
            } else {
                "Ctrl K"
            }
            .to_owned(),
            ask: "Ask \u{201c}{query}\u{201d}".to_owned(),
            list: "Suggestions".to_owned(),
            show_answer: "Show answer".to_owned(),
            esc_stop: "Esc to stop".to_owned(),
            esc_collapse: "Esc to collapse".to_owned(),
            esc_clear: "Esc to clear".to_owned(),
            esc_close: "Esc to close".to_owned(),
            continue_chat: "Continue in chat".to_owned(),
            new_chat: "New question".to_owned(),
            try_again: "Try again".to_owned(),
            follow_ups: "Ask next".to_owned(),
        }
    }
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    key: String,
    label: String,
    hint: Option<String>,
}

/// A spotlight chat being built.
#[must_use]
pub struct SpotlightChat {
    chat: Chat,
    on_send: Option<Callback<String>>,
    actions: Vec<SpotlightAction>,
    follow_ups: Value<Vec<String>>,
    context: Value<Option<String>>,
    on_continue: Option<Callback<()>>,
    on_new_chat: Option<Callback<()>>,
    open: Bind<bool>,
    expanded: Bind<bool>,
    hotkey: Option<char>,
    hotkey_target: Option<gui::Interaction>,
    trigger: bool,
    max_answer_height: f32,
    labels: SpotlightChatLabels,
}

/// A spotlight chat.
pub fn spotlight_chat() -> SpotlightChat {
    SpotlightChat {
        chat: Chat::default(),
        on_send: None,
        actions: Vec::new(),
        follow_ups: Value::Fixed(Vec::new()),
        context: Value::Fixed(None),
        on_continue: None,
        on_new_chat: None,
        open: Bind::default().with_default(false),
        expanded: Bind::default().with_default(false),
        hotkey: Some('k'),
        hotkey_target: None,
        trigger: true,
        max_answer_height: 384.0,
        labels: SpotlightChatLabels::default(),
    }
}

impl SpotlightChat {
    chat_setters!();

    /// Hears what is asked.
    pub fn on_send(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }

    /// The suggested rows, in order.
    pub fn actions(mut self, actions: Vec<SpotlightAction>) -> Self {
        self.actions = actions;
        self
    }

    /// Questions under the finished answer (a value or a closure).
    pub fn follow_ups<M>(mut self, items: impl IntoValue<Vec<String>, M>) -> Self {
        self.follow_ups = items.into_value();
        self
    }

    /// What answers come from, at the footer's start (a value or a closure).
    pub fn context<M>(mut self, context: impl IntoValue<Option<String>, M>) -> Self {
        self.context = context.into_value();
        self
    }

    /// Adds Continue in chat to the answer's footer.
    pub fn on_continue(mut self, f: impl Fn() + 'static) -> Self {
        self.on_continue = Some(Callback::new(move |()| f()));
        self
    }

    /// Adds New question to the answer's footer.
    pub fn on_new_chat(mut self, f: impl Fn() + 'static) -> Self {
        self.on_new_chat = Some(Callback::new(move |()| f()));
        self
    }

    /// Whether the bar is open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// It starts open (or not), kept by the bar.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every open and close.
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.open = self.open.on_change(Callback::new(f));
        self
    }

    /// Whether the answer shows is the caller's, both ways.
    pub fn expanded(mut self, on: impl Into<Model<bool>>) -> Self {
        self.expanded = self.expanded.with_model(on);
        self
    }

    /// The answer shows at first (or not), kept by the bar.
    pub fn default_expanded(mut self, on: bool) -> Self {
        self.expanded = self.expanded.with_default(on);
        self
    }

    /// Hears the answer shown and folded.
    pub fn on_expanded_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.expanded = self.expanded.on_change(Callback::new(f));
        self
    }

    /// The letter that with Mod opens or closes the bar; `None` turns it off.
    pub fn hotkey(mut self, key: Option<char>) -> Self {
        self.hotkey = key;
        self
    }

    /// Handle the shortcut only while focus is inside the node tracking this interaction.
    pub fn hotkey_target(mut self, target: gui::Interaction) -> Self {
        self.hotkey_target = Some(target);
        self
    }

    /// Draw the closed line (default); without it the bar shows only while open.
    pub fn trigger(mut self, on: bool) -> Self {
        self.trigger = on;
        self
    }

    /// The answer's tallest before it scrolls, in px.
    pub fn max_answer_height(mut self, px: f32) -> Self {
        self.max_answer_height = px;
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: SpotlightChatLabels) -> Self {
        self.labels = labels;
        self
    }
}

impl IntoElement for SpotlightChat {
    #[expect(clippy::too_many_lines, reason = "one layout, read top to bottom")]
    fn into_element(self) -> Element {
        let Self {
            chat,
            on_send,
            actions,
            follow_ups,
            context,
            on_continue,
            on_new_chat,
            open,
            expanded,
            hotkey,
            hotkey_target,
            trigger,
            max_answer_height,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let open: UseModel<bool> = once::use_model(open);
            let expanded: UseModel<bool> = once::use_model(expanded);
            let is_open = move || open.get().unwrap_or(false);
            let shown = move || expanded.get().unwrap_or(false);
            let labels = Rc::new(labels);
            let actions = Rc::new(actions);
            // The draft: the caller's model or value when given, else the bar's own.
            let first = match (&chat.draft.model, &chat.draft.value) {
                (Some(m), _) => m.get_untracked(),
                (None, Some(v)) => gui::untrack(|| crate::read(v)),
                (None, None) => chat.draft.default.clone(),
            };
            let field = TextField::new(first);
            if let Some(m) = chat.draft.model.clone() {
                let back = m.clone();
                let _in = gui::watch(
                    move || m.get(),
                    move |t, _| {
                        if field.text() != *t {
                            field.set_text(t.clone());
                        }
                    },
                );
                let _out = gui::watch(move || field.text(), move |t, _| back.set(t.clone()));
            }
            if let Some(v) = chat.draft.value.clone() {
                let _in = gui::watch(
                    move || crate::read(&v),
                    move |t, _| {
                        if field.text() != *t {
                            field.set_text(t.clone());
                        }
                    },
                );
            }
            if let Some(f) = chat.draft.on_change.clone() {
                let _heard = gui::watch(
                    move || field.text(),
                    move |t, _| {
                        let _ = f.call(t.clone());
                    },
                );
            }
            // Clearing the draft (after a send, a picked action, Escape). A value the caller holds is theirs: the bar
            // only tells them it wants it empty and leaves the field showing what they hold.
            let held = chat.draft.model.is_none() && chat.draft.value.is_some();
            let wants_empty = chat.draft.on_change.clone();
            let clear = move || {
                if held {
                    if let Some(f) = &wants_empty {
                        let _ = f.call(String::new());
                    }
                } else {
                    field.set_text("");
                }
            };
            let trigger_focus = FocusHandle::new();
            let _focus = gui::watch(is_open, move |now, _| {
                if *now {
                    field.focus.focus();
                } else {
                    trigger_focus.focus();
                }
            });
            // Mounted open, the input has focus at once.
            gui::component::on_mounted(move || {
                if gui::untrack(is_open) {
                    field.focus.focus();
                }
            });
            let busy = chat.busy();
            let typed = move || !field.text().trim().is_empty();
            let next = {
                let busy = busy.clone();
                // A held value is not the bar's to clear, so Escape skips that step for it.
                move || escape_step(busy(), shown(), typed() && !held)
            };

            let send = on_send.clone();
            let sender = Sender::new(&chat, move |t| call(send.as_ref(), t));
            let ask = {
                let clear = clear.clone();
                move |q: String| {
                    if sender.send(q) {
                        clear();
                        expanded.set(true);
                    }
                }
            };

            // The list: what was typed, then the matching actions.
            let rows = {
                let actions = actions.clone();
                let labels = labels.clone();
                move || {
                    let q = field.text();
                    let q = q.trim();
                    if q.is_empty() {
                        return Vec::new();
                    }
                    let mut out = vec![Row {
                        key: String::new(),
                        label: labels.ask.replace("{query}", q),
                        hint: None,
                    }];
                    out.extend(actions.iter().filter(|a| a.matches(q)).map(|a| Row {
                        key: a.id.clone(),
                        label: a.label.clone(),
                        hint: a.hint.clone(),
                    }));
                    out
                }
            };
            let listed = gui::Computed::new(rows);
            let listing = move || !shown() && listed.with(|r| !r.is_empty());
            let active = Signal::new(0_usize);
            // Under a finished answer the follow ups are the options: Down enters them from the input, Up past the
            // first leaves them, Enter asks the highlighted one.
            let follow: Signal<Option<usize>> = Signal::new(None);
            let following = {
                let f = follow_ups.clone();
                move || shown() && !busy() && !crate::read(&f).is_empty()
            };
            let _reset = gui::watch(
                move || field.text(),
                move |_, _| {
                    active.set(0);
                    follow.set(None);
                },
            );
            let _leave = gui::watch(following.clone(), move |now, _| {
                if !*now {
                    follow.set(None);
                }
            });
            let refs: Signal<BTreeMap<String, NodeRef>> = Signal::new(BTreeMap::new());
            let follow_refs: Signal<BTreeMap<usize, NodeRef>> = Signal::new(BTreeMap::new());
            let run = {
                let ask = ask.clone();
                let clear = clear.clone();
                move |key: &str| {
                    if key.is_empty() {
                        ask(field.text().trim().to_owned());
                        return;
                    }
                    let Some(a) = actions.iter().find(|a| a.id == key) else {
                        return;
                    };
                    match &a.on_select {
                        Some(f) => {
                            let _ = f.call(());
                            clear();
                        }
                        None => ask(a.prompt.clone().unwrap_or_else(|| a.label.clone())),
                    }
                }
            };
            let stop = chat.clone();
            let has_kept = {
                let empty = chat.empty();
                move || !empty()
            };
            let ask_btn = ask.clone();
            let keys = {
                let run = run.clone();
                let has_kept = has_kept.clone();
                let next = next.clone();
                let following = following.clone();
                let fups = follow_ups.clone();
                move |e: &KeyEvent| -> bool {
                    let Key::Named(k) = &e.key else { return false };
                    let n = gui::untrack(|| listed.with(Vec::len));
                    match k {
                        NamedKey::ArrowDown if gui::untrack(listing) => {
                            active.set((active.get_untracked().saturating_add(1)).min(n.saturating_sub(1)));
                            true
                        }
                        NamedKey::ArrowUp if gui::untrack(listing) => {
                            active.set(active.get_untracked().saturating_sub(1));
                            true
                        }
                        NamedKey::ArrowDown if gui::untrack(&following) => {
                            let last = gui::untrack(|| crate::read(&fups).len()).saturating_sub(1);
                            let at = follow.get_untracked().map_or(0, |i| i.saturating_add(1));
                            follow.set(Some(at.min(last)));
                            true
                        }
                        NamedKey::ArrowUp if gui::untrack(&following) => {
                            follow.set(follow.get_untracked().and_then(|i| i.checked_sub(1)));
                            true
                        }
                        NamedKey::ArrowDown if !gui::untrack(shown) && gui::untrack(&has_kept) => {
                            expanded.set(true);
                            true
                        }
                        NamedKey::Enter
                            if !e.modifiers.shift && follow.get_untracked().is_some() && gui::untrack(&following) =>
                        {
                            let pick = follow
                                .get_untracked()
                                .and_then(|i| gui::untrack(|| crate::read(&fups)).get(i).cloned());
                            follow.set(None);
                            if let Some(q) = pick {
                                ask(q);
                            }
                            true
                        }
                        NamedKey::Enter if !e.modifiers.shift => {
                            let key = gui::untrack(|| listed.with(|r| r.get(active.get()).map(|r| r.key.clone())));
                            match key {
                                Some(k) if gui::untrack(listing) => run(&k),
                                _ => {
                                    let q = field.text().trim().to_owned();
                                    if !q.is_empty() {
                                        ask(q);
                                    }
                                }
                            }
                            true
                        }
                        NamedKey::Escape => {
                            match gui::untrack(&next) {
                                EscapeStep::Stop => {
                                    let _ = stop.stop();
                                }
                                EscapeStep::Collapse => expanded.set(false),
                                EscapeStep::Clear => clear(),
                                EscapeStep::Close => open.set(false),
                            }
                            true
                        }
                        _ => false,
                    }
                }
            };
            let list = {
                let run = run.clone();
                move || {
                    let run = run.clone();
                    div()
                        .named("spotlight-chat-list")
                        .role(Role::ListBox)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .padding(4.0)
                        .border_top(1.0)
                        .border_color(move || c.get().border)
                        .animation(motion::fade_in(motion::FAST))
                        .child(each(
                            move || listed.get(),
                            |r: &Row| r.key.clone(),
                            move |row| {
                                let run = run.clone();
                                let node = NodeRef::new();
                                let mine = row.key();
                                let add = mine.clone();
                                gui::component::on_mounted(move || {
                                    refs.update(|m| {
                                        m.insert(add, node);
                                    });
                                });
                                let on = move || row.index() == active.get();
                                div()
                                    .named("spotlight-chat-row")
                                    .node_ref(Some(node))
                                    .role(Role::ListBoxOption)
                                    .aria_selected(move || Some(on()))
                                    .aria_label(move || Some(row.with_item(|r| r.label.clone())))
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .height(34.0)
                                    .padding_x(10.0)
                                    .radius(move || c.get().radius.md)
                                    .text_size(13.0)
                                    .cursor(Cursor::Pointer)
                                    .background(move || on().then(|| c.get().fill))
                                    .on_click(move |_| run(&mine))
                                    .child(
                                        // The row that asks what was typed has the empty key, for its whole life.
                                        icon(if row.key().is_empty() {
                                            Icon::Sparkles
                                        } else {
                                            Icon::ArrowRight
                                        })
                                        .aria_hidden(true)
                                        .size(14.0)
                                        .text_color(move || c.get().fg_muted),
                                    )
                                    .child(
                                        text_bound(move || row.with_item(|r| r.label.clone()))
                                            .flex_grow(1.0)
                                            .line_clamp(1),
                                    )
                                    .child(
                                        text_bound(move || row.with_item(|r| r.hint.clone().unwrap_or_default()))
                                            .text_size(11.0)
                                            .text_color(move || c.get().fg_subtle),
                                    )
                            },
                        ))
                }
            };
            let answer = {
                let chat = chat.clone();
                let labels = labels.clone();
                let follow_ups = follow_ups.clone();
                let sender = ask_btn;
                let following = following.clone();
                move || {
                    let f = follow_ups.clone();
                    let following = following.clone();
                    let ask = sender.clone();
                    let heading = labels.follow_ups.clone();
                    div()
                        .named("spotlight-chat-answer")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .max_height(max_answer_height)
                        .height(max_answer_height)
                        .border_top(1.0)
                        .border_color(move || c.get().border)
                        .animation(motion::fade_in(motion::FAST))
                        .child(thread(
                            c,
                            &chat,
                            ThreadParts::new(
                                ["spotlight-chat-thread", "spotlight-chat-error", "spotlight-chat-retry"],
                                labels.region.clone(),
                                labels.try_again.clone(),
                            )
                            .measure(720.0, 12.0),
                        ))
                        .child(show(following, move || {
                            let ask = ask.clone();
                            let f = f.clone();
                            div()
                                .named("spotlight-chat-follow-ups")
                                .role(Role::ListBox)
                                .aria_label(Some(heading.clone()))
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .padding(4.0)
                                .border_top(1.0)
                                .border_color(move || c.get().border)
                                .child(
                                    div()
                                        .padding_x(10.0)
                                        .padding_y(4.0)
                                        .text_size(11.0)
                                        .text_color(move || c.get().fg_subtle)
                                        .aria_hidden(true)
                                        .child(heading.clone()),
                                )
                                .child(each(
                                    move || crate::read(&f).into_iter().enumerate().collect::<Vec<_>>(),
                                    |r: &(usize, String)| r.0,
                                    move |row| {
                                        let ask = ask.clone();
                                        let node = NodeRef::new();
                                        let at = row.key();
                                        gui::component::on_mounted(move || {
                                            follow_refs.update(|m| {
                                                m.insert(at, node);
                                            });
                                        });
                                        gui::on_cleanup(move || {
                                            if follow_refs.is_alive() {
                                                follow_refs.update(|m| {
                                                    m.remove(&at);
                                                });
                                            }
                                        });
                                        let on = move || follow.get() == Some(at);
                                        let said = move || row.with_item(|r| r.1.clone());
                                        div()
                                            .named("spotlight-chat-follow-up")
                                            .node_ref(Some(node))
                                            .role(Role::ListBoxOption)
                                            .aria_selected(move || Some(on()))
                                            .aria_label(move || Some(said()))
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .gap(8.0)
                                            .height(32.0)
                                            .padding_x(10.0)
                                            .radius(move || c.get().radius.md)
                                            .text_size(13.0)
                                            .cursor(Cursor::Pointer)
                                            .background(move || on().then(|| c.get().fill))
                                            .on_click(move |_| ask(gui::untrack(said)))
                                            .child(
                                                icon(Icon::ArrowRight)
                                                    .aria_hidden(true)
                                                    .size(14.0)
                                                    .text_color(move || c.get().fg_muted),
                                            )
                                            .child(text_bound(said).flex_grow(1.0).line_clamp(1))
                                    },
                                ))
                        }))
                }
            };
            let footer = {
                let labels = labels.clone();
                move || {
                    let labels = labels.clone();
                    let next = next.clone();
                    let context = context.clone();
                    let (go_on, fresh) = (on_continue.clone(), on_new_chat.clone());
                    div()
                        .named("spotlight-chat-footer")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .padding_x(12.0)
                        .height(36.0)
                        .border_top(1.0)
                        .border_color(move || c.get().border)
                        .text_size(11.0)
                        .text_color(move || c.get().fg_subtle)
                        .child(
                            text_bound(move || crate::read(&context).unwrap_or_default())
                                .flex_grow(1.0)
                                .line_clamp(1),
                        )
                        .when(go_on.is_some(), |d| {
                            d.child(
                                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                                    .named("spotlight-chat-continue")
                                    .child(labels.continue_chat.clone())
                                    .on_click(move |_| call(go_on.as_ref(), ())),
                            )
                        })
                        .when(fresh.is_some(), |d| {
                            d.child(
                                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                                    .named("spotlight-chat-new")
                                    .child(labels.new_chat.clone())
                                    .on_click(move |_| call(fresh.as_ref(), ())),
                            )
                        })
                        .child(
                            text_bound(move || {
                                match next() {
                                    EscapeStep::Stop => &labels.esc_stop,
                                    EscapeStep::Collapse => &labels.esc_collapse,
                                    EscapeStep::Clear => &labels.esc_clear,
                                    EscapeStep::Close => &labels.esc_close,
                                }
                                .clone()
                            })
                            .named("spotlight-chat-next"),
                        )
                }
            };
            let bar = {
                let labels = labels.clone();
                let keys = keys.clone();
                let disabled = chat.disabled.clone();
                move || {
                    let keys = keys.clone();
                    let has_kept = has_kept.clone();
                    let following = following.clone();
                    let disabled = disabled.clone();
                    let words = labels.show_answer.clone();
                    div()
                        .named("spotlight-chat")
                        .role(Role::Region)
                        .aria_label(Some(labels.region.clone()))
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .width(pct(100.0))
                        .max_width(640.0)
                        .overflow(Overflow::Hidden)
                        .radius(move || c.get().radius.xl)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .background(move || Some(c.get().bg))
                        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Lg))
                        .animation(motion::enter(motion::PANEL))
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(10.0)
                                .padding_x(14.0)
                                .height(48.0)
                                .child(
                                    icon(Icon::Search)
                                        .aria_hidden(true)
                                        .size(16.0)
                                        .text_color(move || c.get().fg_muted),
                                )
                                .child(
                                    text_input(&field)
                                        .named("spotlight-chat-input")
                                        .role(Role::ComboBox)
                                        .aria_label(Some(labels.region.clone()))
                                        .aria_expanded({
                                            let following = following.clone();
                                            move || Some(listing() || following())
                                        })
                                        .active_descendant({
                                            move || {
                                                if following() {
                                                    let at = follow.get()?;
                                                    return follow_refs.with(|m| m.get(&at).copied());
                                                }
                                                if !listing() {
                                                    return None;
                                                }
                                                let key =
                                                    listed.with(|r| r.get(active.get()).map(|r| r.key.clone()))?;
                                                refs.with(|m| m.get(&key).copied())
                                            }
                                        })
                                        .placeholder(labels.placeholder.clone())
                                        .disabled(move || crate::read(&disabled))
                                        .flex_grow(1.0)
                                        .text_size(15.0)
                                        .on_key_down(move |e| keys(e)),
                                )
                                .child(show(
                                    move || !shown() && has_kept() && !listing(),
                                    move || {
                                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                                            .named("spotlight-chat-show")
                                            .child(words.clone())
                                            .on_click(move |_| expanded.set(true))
                                    },
                                )),
                        )
                        .child(show(listing, list.clone()))
                        .child(show(shown, answer.clone()))
                        .child(show(move || shown() || listing(), footer.clone()))
                }
            };
            let line = {
                move || {
                    let i = Interaction::new();
                    div()
                        .named("spotlight-chat-trigger")
                        .interaction(i)
                        .track_focus(trigger_focus)
                        .role(Role::Button)
                        .focusable()
                        .aria_label(Some(labels.placeholder.clone()))
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(10.0)
                        .width(pct(100.0))
                        .max_width(640.0)
                        .height(44.0)
                        .padding_x(14.0)
                        .radius(move || c.get().radius.xl)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .background(move || Some(c.get().bg))
                        .text_size(14.0)
                        .text_color(move || c.get().fg_muted)
                        .cursor(Cursor::Text)
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| open.set(true))
                        .child(icon(Icon::Search).aria_hidden(true).size(16.0))
                        .child(text(labels.placeholder.clone()).flex_grow(1.0))
                        .child(text(labels.shortcut.clone()).aria_hidden(true).text_size(12.0))
                }
            };
            let toggle = hotkey.map(|k| k.to_ascii_lowercase().to_string());
            div()
                .named("spotlight-chat-host")
                .display(Display::Flex)
                .justify_content(Justify::Center)
                .width(pct(100.0))
                .on_window_key(move |e: &KeyEvent| {
                    if hotkey_target.is_some_and(|target| !target.focus_within()) {
                        return false;
                    }
                    let Some(k) = &toggle else { return false };
                    match &e.key {
                        Key::Character(ch) if e.modifiers.primary() && ch.eq_ignore_ascii_case(k) => {
                            open.set(!gui::untrack(is_open));
                            true
                        }
                        _ => false,
                    }
                })
                .child(show(is_open, bar))
                .child(show(move || trigger && !is_open(), line))
        })
        .into_element()
    }
}
