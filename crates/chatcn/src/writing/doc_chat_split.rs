//! The document on the left, the chat on the right. A selection in the document becomes a quote chip in the
//! composer, quotes point back to their passage, and answers insert into the document after the passage they are
//! about.
//!
//! Select text in the document and Ask about this appears; it, or Mod+L, attaches the passage as a quote chip.
//! Pointing at a chip, in the composer or in the thread, marks its passage in the margin and tints it over 150 ms.
//! Answers flagged insertable get Insert in document, which calls `on_insert` with the block of the last quote;
//! inserted blocks keep an accent margin and Keep or Undo until decided. The composer is
//! [`crate::composer::prompt_input`], so Enter, Shift+Enter, input methods and Stop behave as everywhere else;
//! Escape stops a streaming answer. A send clears the question and its chips only once it is accepted (the status
//! moves on or a message arrives); an error keeps them. Read only (`disabled`) allows no quoting, sending or
//! inserting.
//!
//! gui gives no geometry for a text range, so Ask about this sits at the top of the selected block, not over the
//! selection itself (filed with the selection toolbar).

use gui::component::{each, once, show};
use gui::list::{ListRow, ListState, virtual_each};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, NamedKey, Role, Signal, TextField, div, text, text_bound, text_input};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{Latest, Win, at, col, glyph, row, rows};
use crate::composer::{PromptInputProps, SendStatus, prompt_input};
use crate::conversation::parts::announcer;
use crate::conversation::{CaretStatus, StreamingCaretProps, streaming_caret};
use crate::evals::scores_parts::OnePress;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a document block is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocBlockKind {
    /// Body text.
    #[default]
    Paragraph,
    /// A heading.
    Heading,
}

/// A block of the document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DocBlock {
    /// Unique id.
    pub id: String,
    /// What it is.
    pub kind: DocBlockKind,
    /// Its text.
    pub text: String,
    /// An inserted answer not yet kept or undone.
    pub inserted: bool,
}

impl DocBlock {
    /// A paragraph.
    #[must_use]
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind: DocBlockKind::Paragraph,
            text: text.into(),
            inserted: false,
        }
    }

    setters!(kind: DocBlockKind, inserted: bool);
}

/// A passage quoted into the chat.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DocQuote {
    /// Unique id.
    pub id: String,
    /// The block it came from.
    pub block_id: String,
    /// The quoted words.
    pub text: String,
}

impl DocQuote {
    /// Quote `id` of `text` from block `block_id`.
    #[must_use]
    pub fn new(id: impl Into<String>, block_id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            block_id: block_id.into(),
            text: text.into(),
        }
    }
}

/// Who wrote a message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocRole {
    /// The person asking.
    #[default]
    User,
    /// The assistant.
    Assistant,
}

/// A message of the thread.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DocMessage {
    /// Unique id.
    pub id: String,
    /// Who wrote it.
    pub role: DocRole,
    /// Its words.
    pub text: String,
    /// The quotes it was asked about.
    pub context: Vec<DocQuote>,
    /// An answer that can go into the document.
    pub insertable: bool,
    /// Still arriving.
    pub streaming: bool,
}

impl DocMessage {
    /// A question `id`.
    #[must_use]
    pub fn user(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            role: DocRole::User,
            text: text.into(),
            ..Self::default()
        }
    }

    /// An answer `id`.
    #[must_use]
    pub fn assistant(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            role: DocRole::Assistant,
            text: text.into(),
            ..Self::default()
        }
    }

    setters!(context: Vec<DocQuote>, insertable: bool, streaming: bool);
}

/// Where the chat is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DocChatStatus {
    /// Ready.
    #[default]
    Idle,
    /// Sent, nothing back yet.
    Submitting,
    /// An answer is arriving: Send becomes Stop.
    Streaming,
    /// It failed; the question and quotes are kept.
    Error,
}

/// A question sent with its quotes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DocSend {
    /// The question.
    pub text: String,
    /// The quotes it is about.
    pub context: Vec<DocQuote>,
}

/// What a doc chat split shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct DocChatSplitProps {
    /// The document heading.
    pub title: String,
    /// The line under it.
    pub meta: Option<String>,
    /// The document.
    pub blocks: Vec<DocBlock>,
    /// The thread.
    pub messages: Vec<DocMessage>,
    /// Where the chat is.
    pub status: DocChatStatus,
    /// What went wrong and how to fix it.
    pub error: Option<String>,
    /// Read only.
    pub disabled: bool,
    /// A question sent.
    pub on_send: Option<Callback<DocSend>>,
    /// Insert in document: the answer and the block it goes after.
    pub on_insert: Option<Callback<(DocMessage, String)>>,
    /// Keep an inserted block.
    pub on_keep_insert: Option<Callback<String>>,
    /// Undo an inserted block.
    pub on_undo_insert: Option<Callback<String>>,
    /// Stop a streaming answer.
    pub on_stop: Option<Callback<()>>,
    /// Retry after an error.
    pub on_retry: Option<Callback<()>>,
}

impl DocChatSplitProps {
    /// `blocks` under `title`, with the thread `messages`.
    #[must_use]
    pub fn new(title: impl Into<String>, blocks: Vec<DocBlock>, messages: Vec<DocMessage>) -> Self {
        Self {
            title: title.into(),
            blocks,
            messages,
            ..Self::default()
        }
    }

    setters!(
        title: String,
        meta: Option<String>,
        blocks: Vec<DocBlock>,
        messages: Vec<DocMessage>,
        status: DocChatStatus,
        error: Option<String>,
        disabled: bool,
    );

    /// A question sent: `f(send)`.
    #[must_use]
    pub fn on_send(mut self, f: impl Fn(DocSend) + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }

    /// Insert in document: `f(message, after_block_id)`.
    #[must_use]
    pub fn on_insert(mut self, f: impl Fn(DocMessage, String) + 'static) -> Self {
        self.on_insert = Some(Callback::new(move |(m, b)| f(m, b)));
        self
    }

    /// Keep an inserted block: `f(block_id)`.
    #[must_use]
    pub fn on_keep_insert(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_keep_insert = Some(Callback::new(f));
        self
    }

    /// Undo an inserted block: `f(block_id)`.
    #[must_use]
    pub fn on_undo_insert(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_undo_insert = Some(Callback::new(f));
        self
    }

    /// Stop: `f()`.
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }

    /// Retry: `f()`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The block an answer goes after: the block of the last quote of the question before it (when that block is
    /// still in the document), else the last block.
    #[must_use]
    pub fn insert_after(&self, message_id: &str) -> Option<String> {
        let at = self.messages.iter().position(|m| m.id == message_id)?;
        let quoted = self
            .messages
            .iter()
            .take(at)
            .rev()
            .find(|m| m.role == DocRole::User)
            .and_then(|m| m.context.last())
            .map(|q| q.block_id.clone())
            .filter(|b| self.blocks.iter().any(|x| x.id == *b));
        quoted.or_else(|| self.blocks.last().map(|b| b.id.clone()))
    }
}

/// A doc chat split being built; see [`doc_chat_split`].
#[must_use]
pub struct DocChatSplit {
    props: Value<DocChatSplitProps>,
    context: Bind<Vec<DocQuote>>,
}

/// A document beside its chat (`props` a value or a closure).
pub fn doc_chat_split<M>(props: impl IntoValue<DocChatSplitProps, M>) -> DocChatSplit {
    DocChatSplit {
        props: props.into_value(),
        context: Bind::default_value(Vec::new()),
    }
}

impl DocChatSplit {
    bind_setters!(context: Vec<DocQuote>, context_model, context, default_context, on_context_change);
}

/// The shortest selection that can be quoted, in characters.
const MIN_QUOTE: usize = 2;
/// The tallest the document's window grows before it scrolls.
const DOC_HEIGHT: f32 = 560.0;
/// The tallest the thread's window grows before it scrolls.
const THREAD_HEIGHT: f32 = 420.0;

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<DocChatSplitProps>,
    latest: Latest<DocChatSplitProps>,
    /// The block whose passage a pointed-at chip marks.
    marked: Signal<Option<String>>,
    /// The selection that can be quoted now: block id and words.
    selection: Signal<Option<(String, String)>>,
    quote: Signal<Option<Callback<()>>>,
    said: Signal<String>,
}

impl Cx {
    fn quote_now(self) {
        if let Some(f) = self.quote.get_untracked() {
            f.call(());
        }
    }
}

/// A quote chip: its words, a remove button when `remove` is given; pointing at it marks its passage.
fn chip(cx: Cx, q: impl Fn() -> DocQuote + Copy + 'static, remove: Option<Callback<String>>) -> gui::Div {
    let c = cx.c;
    let i = Interaction::new();
    let _hover = gui::watch(
        move || i.hovered(),
        move |h, _| {
            let block = q().block_id;
            if *h {
                cx.marked.set(Some(block));
            } else if cx.marked.get_untracked().as_deref() == Some(block.as_str()) {
                cx.marked.set(None);
            }
        },
    );
    gui::on_cleanup(move || {
        if cx.marked.is_alive() {
            cx.marked.set(None);
        }
    });
    let has_remove = remove.is_some();
    row(6.0)
        .named("doc-chat-split-chip")
        .interaction(i)
        .max_width(pct(100.0))
        .padding_x(8.0)
        .height(24.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().fill)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(glyph(gui::Icon::AlignLeft, 11.0))
        .child(
            text_bound(move || q().text)
                .truncate(true)
                .nowrap(true)
                .flex_shrink(1.0)
                .min_width(0.0),
        )
        .child(show(
            move || has_remove,
            move || {
                let remove = remove.clone();
                div()
                    .named("doc-chat-split-chip-remove")
                    .role(Role::Button)
                    .focusable()
                    .aria_label(move || Some(format!("Remove quote {}", q().text)))
                    .size(16.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .icon_size(11.0)
                    .hit_slop(6.0)
                    .cursor(Cursor::Pointer)
                    .on_click(move |_| {
                        if let Some(f) = &remove {
                            f.call(q().id);
                        }
                    })
                    .child(gui::icon(gui::Icon::X))
            },
        ))
}

/// A document block: selectable text, marked when a chip points at it, Keep and Undo while inserted.
fn block(cx: Cx, r: Win<DocBlock>) -> gui::Div {
    let Cx { c, data, latest, .. } = cx;
    let id = r.item_untracked().id;
    // The field starts from the block as it is now; later text flows in through the watch below.
    let field = TextField::new(r.item_untracked().text);
    let _incoming = gui::watch(
        move || r.with_item(|b| b.text.clone()),
        move |t, _| {
            if field.with_value(|v| v != t.as_str()) {
                field.set_text(t.clone());
            }
        },
    );
    let sel_id = id.clone();
    let _sel = gui::watch(
        move || field.edit.with(|e| e.selected_text().to_owned()),
        move |words, _| {
            let mine = cx.selection.get_untracked().is_some_and(|(b, _)| b == sel_id);
            if words.trim().chars().count() >= MIN_QUOTE {
                cx.selection.set(Some((sel_id.clone(), words.trim().to_owned())));
            } else if mine {
                cx.selection.set(None);
            }
        },
    );
    let marked = {
        let id = id.clone();
        Computed::new(move || cx.marked.with(|m| m.as_deref() == Some(id.as_str())))
    };
    let asking = {
        Computed::new(move || {
            !data.with(|p| p.disabled) && cx.selection.with(|s| s.as_ref().is_some_and(|(b, _)| *b == id))
        })
    };
    let heading = move || r.with_item(|b| b.kind == DocBlockKind::Heading);
    let inserted = move || r.with_item(|b| b.inserted);
    // Keep and Undo decide the inserted block: one answer until the block is no longer pending.
    let guard = OnePress::new(move || r.with_item(|b| (b.id.clone(), b.inserted)));
    let decide = move |keep: bool| {
        let id = r.item_untracked().id;
        if data.with_untracked(|p| p.disabled) || !guard.take() {
            return;
        }
        let f = latest.now(|p| {
            if keep {
                p.on_keep_insert.clone()
            } else {
                p.on_undo_insert.clone()
            }
        });
        if let Some(f) = f {
            f.call(id);
        }
    };
    div()
        .named("doc-chat-split-block")
        .position(Position::Relative)
        .padding_left(14.0)
        .padding_bottom(14.0)
        .radius(move || c.get().radius.sm)
        .background(move || marked.get().then(|| c.get().accent.opacity(0.12)))
        .transition(Properties::BACKGROUND)
        .duration_ms(150.0)
        .child(
            // The margin mark: a second cue beside the tint, so linked passages read without colour.
            div()
                .named("doc-chat-split-margin")
                .aria_hidden(true)
                .position(Position::Absolute)
                .left(0.0)
                .top(2.0)
                .bottom(2.0)
                .width(3.0)
                .radius(1.5)
                .background(move || c.get().accent)
                .opacity(move || if marked.get() || inserted() { 1.0 } else { 0.0 })
                .transition(Properties::OPACITY)
                .duration_ms(150.0),
        )
        .child(
            text_input(&field)
                .named("doc-chat-split-text")
                .multiline()
                .read_only(true)
                .aria_label(move || {
                    Some(if heading() {
                        "Heading".to_owned()
                    } else {
                        "Paragraph".to_owned()
                    })
                })
                .width(pct(100.0))
                .text_size(move || if heading() { 17.0 } else { 14.0 })
                .font_weight(move || if heading() { 600 } else { 400 })
                .line_height(LineHeight::Px(26.0))
                .text_color(move || c.get().fg)
                .selection_color(move || Some(c.get().accent.opacity(0.3))),
        )
        .child(show(
            move || asking.get(),
            move || {
                button(ButtonVariant::Outline, ButtonSize::Xs)
                    .child(glyph(gui::Icon::Sparkles, 12.0))
                    .child(text("Ask about this"))
                    .into_div()
                    .named("doc-chat-split-ask")
                    .position(Position::Absolute)
                    .right(0.0)
                    .top(-28.0)
                    .background(move || c.get().card)
                    .on_click(move |_| cx.quote_now())
            },
        ))
        .child(show(
            move || inserted() && !data.with(|p| p.disabled),
            move || {
                row(6.0)
                    .named("doc-chat-split-inserted")
                    .margin_top(6.0)
                    .child(
                        text("Inserted answer")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Xs)
                            .disabled(move || guard.held())
                            .child(text("Undo"))
                            .into_div()
                            .named("doc-chat-split-undo")
                            .on_click(move |_| decide(false)),
                    )
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Xs)
                            .disabled(move || guard.held())
                            .child(text("Keep"))
                            .into_div()
                            .named("doc-chat-split-keep")
                            .on_click(move |_| decide(true)),
                    )
            },
        ))
}

/// A message: a question with its chips, or an answer with its caret and Insert in document.
fn message(cx: Cx, r: Win<DocMessage>) -> gui::Div {
    let Cx { c, data, latest, .. } = cx;
    let user = move || r.with_item(|m| m.role == DocRole::User);
    // Insert decides where the answer goes: one answer until the document or the status moves.
    let insert = OnePress::new(move || data.with(|p| (p.blocks.iter().filter(|b| b.inserted).count(), p.status)));
    col(6.0)
        .named("doc-chat-split-message")
        .padding_bottom(14.0)
        .role(Role::Article)
        .aria_label(move || Some(if user() { "You" } else { "Assistant" }.to_owned()))
        .align_items(move || if user() { Align::End } else { Align::Start })
        .child(col(4.0).align_items(Align::End).child(each(
            move || {
                r.with_item(|m| {
                    if m.role == DocRole::User {
                        m.context.clone()
                    } else {
                        Vec::new()
                    }
                })
            },
            |q: &DocQuote| q.id.clone(),
            move |q| chip(cx, move || q.item(), None),
        )))
        .child(
            row(0.0)
                .align_items(Align::End)
                .flex_wrap(true)
                .max_width(pct(92.0))
                .padding_x(move || if user() { 12.0 } else { 0.0 })
                .padding_y(move || if user() { 8.0 } else { 0.0 })
                .radius(move || c.get().radius.lg)
                .border(move || if user() { 1.0 } else { 0.0 })
                .border_color(move || c.get().border)
                .background(move || user().then(|| c.get().bg_subtle))
                .child(
                    text_bound(move || r.with_item(|m| m.text.clone()))
                        .named("doc-chat-split-message-text")
                        .flex_shrink(1.0)
                        .min_width(0.0)
                        .text_size(13.0)
                        .line_height(LineHeight::Px(22.0)),
                )
                .child(show(
                    move || r.with_item(|m| m.streaming),
                    || {
                        streaming_caret(
                            StreamingCaretProps::default()
                                .text_size(13.0)
                                .status(CaretStatus::Streaming),
                        )
                    },
                )),
        )
        .child(show(
            move || {
                r.with_item(|m| m.role == DocRole::Assistant && m.insertable && !m.streaming)
                    && data.with(|p| !p.disabled && p.on_insert.is_some())
            },
            move || {
                button(ButtonVariant::Outline, ButtonSize::Xs)
                    .disabled(move || insert.held())
                    .child(glyph(gui::Icon::FilePlus, 12.0))
                    .child(text("Insert in document"))
                    .into_div()
                    .named("doc-chat-split-insert")
                    .on_click(move |_| {
                        let m = r.item_untracked();
                        if data.with_untracked(|p| p.disabled) || !insert.take() {
                            return;
                        }
                        let Some(after) = data.with_untracked(|p| p.insert_after(&m.id)) else {
                            return;
                        };
                        cx.said.set("Inserted the answer in the document".to_owned());
                        if let Some(f) = latest.now(|p| p.on_insert.clone()) {
                            f.call((m, after));
                        }
                    })
            },
        ))
}

impl IntoElement for DocChatSplit {
    fn into_element(self) -> Element {
        let Self { props, context } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let context = once::use_model(context);
            let chips = Computed::new(move || context.get().unwrap_or_default());
            let disabled = move || data.with(|p| p.disabled);
            let selection = Signal::new(None::<(String, String)>);
            let said = Signal::new(String::new());
            let quote = Signal::new(Some(Callback::new(move |()| {
                if data.with_untracked(|p| p.disabled) {
                    return;
                }
                let Some((block, words)) = selection.get_untracked() else {
                    return;
                };
                let mut now = chips.get_untracked();
                if now.iter().any(|q| q.block_id == block && q.text == words) {
                    return;
                }
                // A fresh id no quote here, in the thread or from the caller, has.
                let taken = |id: &str| {
                    now.iter().any(|q| q.id == id)
                        || data.with_untracked(|p| p.messages.iter().flat_map(|m| m.context.iter()).any(|q| q.id == id))
                };
                let mut n = now.len();
                let fresh = loop {
                    n = n.saturating_add(1);
                    let id = format!("quote-{n}");
                    if !taken(&id) {
                        break id;
                    }
                };
                now.push(DocQuote::new(fresh, block, words.clone()));
                context.set(now);
                said.set(format!("Quoted “{words}”"));
            })));
            let cx = Cx {
                c,
                data,
                latest,
                marked: Signal::new(None),
                selection,
                quote,
                said,
            };
            // Send and Retry are answered by the app: held only while its callback runs, so a send the app leaves
            // as it was (the same status, a new error) can go again.
            let press = OnePress::new(|| ());
            // The question being written. It and the chips clear only once a send is accepted; `sent` waits for that
            // and gates nothing.
            let draft = Signal::new(String::new());
            let sent = Signal::new(false);
            let _accepted = gui::watch(
                move || data.with(|p| (p.status, p.messages.len())),
                move |(status, len), (_, was)| {
                    if !sent.get_untracked() {
                        return;
                    }
                    if matches!(status, DocChatStatus::Submitting | DocChatStatus::Streaming) || len > was {
                        sent.set(false);
                        draft.set(String::new());
                        context.set(Vec::new());
                    } else if *status == DocChatStatus::Error {
                        sent.set(false);
                    }
                },
            );
            let remove = Callback::new(move |id: String| {
                let mut now = chips.get_untracked();
                now.retain(|q| q.id != id);
                context.set(now);
            });
            let composer = prompt_input(
                PromptInputProps::default()
                    .label("Ask about the document".to_owned())
                    .clear_on_submit(false)
                    .placeholder("Ask about the document…".to_owned())
                    .disabled(disabled)
                    .status(move || match data.with(|p| p.status) {
                        DocChatStatus::Submitting => SendStatus::Submitting,
                        DocChatStatus::Streaming => SendStatus::Streaming,
                        DocChatStatus::Idle | DocChatStatus::Error => SendStatus::Idle,
                    })
                    .on_submit(move |s| {
                        if data.with_untracked(|p| p.disabled) || s.text.trim().is_empty() {
                            return;
                        }
                        let send = DocSend {
                            text: s.text,
                            context: chips.get_untracked(),
                        };
                        sent.set(true);
                        // An Enter re-entered from the app's send is dropped.
                        press.run(|| {
                            if let Some(f) = latest.now(|p| p.on_send.clone()) {
                                f.call(send);
                            }
                        });
                    })
                    .on_stop(move || {
                        if let Some(f) = latest.now(|p| p.on_stop.clone()) {
                            f.call(());
                        }
                    }),
            )
            .model(draft)
            .header(
                move || chips.with(|v| !v.is_empty()),
                move || {
                    let remove = remove.clone();
                    row(6.0)
                        .named("doc-chat-split-chips")
                        .flex_wrap(true)
                        .padding_x(10.0)
                        .padding_top(8.0)
                        .child(each(
                            move || chips.get(),
                            |q: &DocQuote| q.id.clone(),
                            move |q| chip(cx, move || q.item(), Some(remove.clone())),
                        ))
                },
            );
            let blocks_list = ListState::new(48.0);
            blocks_list.fit_rows(Some(DOC_HEIGHT));
            let thread_list = ListState::new(64.0);
            thread_list.fit_rows(Some(THREAD_HEIGHT));
            thread_list.follow_tail(true);
            thread_list.scroll_to_end();
            let document = col(14.0)
                .named("doc-chat-split-document")
                .role(Role::Article)
                .aria_label(move || Some(data.with(|p| p.title.clone())))
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_width(0.0)
                .padding(40.0)
                .child(
                    col(4.0)
                        .margin_bottom(10.0)
                        .child(
                            text_bound(move || data.with(|p| p.title.clone()))
                                .role(Role::Heading)
                                .text_size(22.0)
                                .font_weight(600),
                        )
                        .child(show(
                            move || data.with(|p| p.meta.is_some()),
                            move || {
                                text_bound(move || data.with(|p| p.meta.clone().unwrap_or_default()))
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted)
                            },
                        )),
                )
                // Windowed: a long document mounts the blocks near the viewport, each with its own field.
                .child(virtual_each(
                    &blocks_list,
                    move || rows(data.with(|p| p.blocks.len())),
                    move |i| data.with(|p| p.blocks.get(at(i)).map_or(i, |b| gui::key_of(&b.id))),
                    move |lr: ListRow| {
                        block(
                            cx,
                            Win::new(move || data.with(|p| p.blocks.get(at(lr.index())).cloned().unwrap_or_default())),
                        )
                    },
                ));
            let chat = col(12.0)
                .named("doc-chat-split-chat")
                .role(Role::Region)
                .aria_label("Chat about the document")
                .width(340.0)
                .flex_shrink(0.0)
                .padding(12.0)
                .border_left(1.0)
                .border_color(move || c.get().border)
                .child(
                    col(0.0)
                        .named("doc-chat-split-thread")
                        .role(Role::Log)
                        .flex_grow(1.0)
                        // Windowed, following the newest message: a long thread mounts what is in view.
                        .child(virtual_each(
                            &thread_list,
                            move || rows(data.with(|p| p.messages.len())),
                            move |i| data.with(|p| p.messages.get(at(i)).map_or(i, |m| gui::key_of(&m.id))),
                            move |lr: ListRow| {
                                message(
                                    cx,
                                    Win::new(move || {
                                        data.with(|p| p.messages.get(at(lr.index())).cloned().unwrap_or_default())
                                    }),
                                )
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.messages.is_empty()),
                            move || {
                                text("Select text in the document to quote it, then ask.")
                                    .named("doc-chat-split-empty")
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| p.status == DocChatStatus::Error),
                    move || {
                        row(8.0)
                            .named("doc-chat-split-error")
                            .role(Role::Alert)
                            .align_items(Align::Start)
                            .padding(10.0)
                            .radius(move || c.get().radius.lg)
                            .border(1.0)
                            .border_color(move || c.get().status.red.border)
                            .background(move || c.get().status.red.bg)
                            .child(
                                text_bound(move || {
                                    data.with(|p| p.error.clone().unwrap_or_else(|| "The answer failed.".into()))
                                })
                                .flex_grow(1.0)
                                .flex_shrink(1.0)
                                .min_width(0.0)
                                .text_size(12.0),
                            )
                            .child(show(
                                move || data.with(|p| p.on_retry.is_some()),
                                move || {
                                    button(ButtonVariant::Outline, ButtonSize::Xs)
                                        .child(text("Retry"))
                                        .into_div()
                                        .named("doc-chat-split-retry")
                                        .on_click(move |_| {
                                            press.run(|| {
                                                if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                                    f.call(());
                                                }
                                            });
                                        })
                                },
                            ))
                    },
                ))
                .child(composer);
            row(0.0)
                .named("doc-chat-split")
                .align_items(Align::Stretch)
                .min_height(460.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .overflow(Overflow::Hidden)
                .on_key_down(move |e| {
                    let ch = e.text.as_deref().map(str::to_lowercase);
                    if e.modifiers.primary() && ch.as_deref() == Some("l") {
                        cx.quote_now();
                        return true;
                    }
                    if e.is(NamedKey::Escape) && data.with_untracked(|p| p.status == DocChatStatus::Streaming) {
                        if let Some(f) = latest.now(|p| p.on_stop.clone()) {
                            f.call(());
                        }
                        return true;
                    }
                    false
                })
                .child(document)
                .child(chat)
                .child(announcer("doc-chat-split-announce", move || said.get()))
        })
        .into_element()
    }
}
