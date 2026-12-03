//! Receipt chat: a chat drawn as a receipt printer. Each answer prints out of a slot above the composer, the paper
//! feeding up a line at a time as the text streams, then it is cut with a torn edge and lifts into the thread, so a
//! thread reads as a stack of receipts.
//!
//! Markdown tables print as receipt lines with the last column on the right; a bold row is a total with a dashed
//! rule above it. A printer prints whole lines: a table row appears once it has fully arrived. The head carries the
//! title, the receipt number and the time; the foot the model, tokens and time from [`ReceiptMeta`], Stopped early,
//! then a barcode drawn from the message id. Only text parts print.
//!
//! The thread is a `log` of real text and each receipt an `article` named by its number; the torn edges, slot and
//! barcode are hidden from assistive technology. The finished answer is said once through a polite live region.
//! Enter sends, Shift Enter adds a line, Escape stops printing. The cut lifts the receipt 10 px with a lean under one
//! degree over 300 ms; reduced motion keeps every receipt still.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, Live, Model, NamedKey, Role as AriaRole, Signal, TextField, div,
    icon, text_bound,
};

use crate::contract::{ChatcnMessage, ChatcnPart, Role, TextState};
use crate::conversation::parts::call;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where the chat is (AI SDK `useChat` status).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReceiptStatus {
    /// Waiting for a message.
    #[default]
    Ready,
    /// Sent; nothing printed yet.
    Submitted,
    /// Printing.
    Streaming,
    /// The answer was lost.
    Error,
}

/// How the paper moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReceiptFeed {
    /// Line by line, in small motor steps.
    #[default]
    Stepper,
    /// Eased.
    Smooth,
}

/// What a receipt's foot says about its message.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ReceiptMeta {
    /// The model.
    pub model: Option<String>,
    /// Tokens used.
    pub tokens: Option<u64>,
    /// How long it took, milliseconds.
    pub duration_ms: Option<u64>,
    /// When, as the head shows it ("11:20 PM").
    pub time: Option<String>,
    /// It stopped early.
    pub stopped: bool,
}

impl ReceiptMeta {
    setters!(
        model: Option<String>,
        tokens: Option<u64>,
        duration_ms: Option<u64>,
        time: Option<String>,
        stopped: bool,
    );
}

/// Every string a receipt chat shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReceiptChatLabels {
    /// The input's placeholder.
    pub placeholder: String,
    /// Shown above an empty roll.
    pub empty: String,
    /// While waiting for the first line.
    pub thinking: String,
    /// The foot of a stopped receipt.
    pub stopped: String,
    /// The retry button.
    pub retry: String,
    /// Send.
    pub send: String,
    /// Stop.
    pub stop: String,
}

impl Default for ReceiptChatLabels {
    fn default() -> Self {
        Self {
            placeholder: "Ask anything…".to_owned(),
            empty: "Ask anything. The answer prints here.".to_owned(),
            thinking: "Thinking".to_owned(),
            stopped: "Stopped early".to_owned(),
            retry: "Retry response".to_owned(),
            send: "Send".to_owned(),
            stop: "Stop printing".to_owned(),
        }
    }
}

/// One printed line of a receipt.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ReceiptLine {
    /// Words, wrapped to the paper.
    Text(String),
    /// A table's head row: muted.
    Head(String, String),
    /// A table row: the first columns on the left, the last on the right.
    Row(String, String),
    /// A bold row: a total, with a dashed rule above.
    Total(String, String),
    /// A gap between paragraphs.
    Gap,
}

/// A cell without its Markdown bold marks.
fn plain(cell: &str) -> (String, bool) {
    let t = cell.trim();
    let bold = t.len() > 4 && t.starts_with("**") && t.ends_with("**");
    (t.trim_matches('*').trim().to_owned(), bold)
}

/// `text` as receipt lines. While `streaming`, a table row that has not fully arrived (no line end yet) is held
/// back, so raw pipes never print.
#[must_use]
pub fn receipt_lines(text: &str, streaming: bool) -> Vec<ReceiptLine> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    for (i, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        let complete = !streaming || i < last;
        if line.starts_with('|') {
            if !complete {
                continue;
            }
            let cells: Vec<&str> = line.trim_matches('|').split('|').collect();
            if cells
                .iter()
                .all(|c| c.trim().chars().all(|ch| matches!(ch, '-' | ':' | ' ')))
            {
                // The separator row: the row above it was the head.
                if let Some(ReceiptLine::Row(a, b)) = out.last().cloned() {
                    out.pop();
                    out.push(ReceiptLine::Head(a, b));
                }
                continue;
            }
            let parts: Vec<(String, bool)> = cells.iter().map(|c| plain(c)).collect();
            let bold = parts.iter().any(|(_, b)| *b);
            let right = parts.last().map(|p| p.0.clone()).unwrap_or_default();
            let left = parts
                .iter()
                .take(parts.len().saturating_sub(1))
                .map(|p| p.0.clone())
                .collect::<Vec<_>>()
                .join(" ");
            out.push(if bold {
                ReceiptLine::Total(left, right)
            } else {
                ReceiptLine::Row(left, right)
            });
        } else if line.is_empty() {
            if !matches!(out.last(), None | Some(ReceiptLine::Gap)) {
                out.push(ReceiptLine::Gap);
            }
        } else {
            out.push(ReceiptLine::Text(line.replace("**", "")));
        }
    }
    while matches!(out.last(), Some(ReceiptLine::Gap)) {
        out.pop();
    }
    out
}

/// A barcode from `id`: bar widths 1 to 3 px, the same for the same id.
#[must_use]
pub fn barcode(id: &str) -> Vec<u8> {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut bars = Vec::new();
    for round in 0..48_u64 {
        for b in id.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h ^= round;
        h = h.wrapping_mul(0x0100_0000_01b3);
        bars.push(u8::try_from(h % 3).unwrap_or(0).saturating_add(1));
    }
    bars
}

/// The answer text of a message: its text parts only.
fn printed(m: &ChatcnMessage) -> (String, bool) {
    let mut text = String::new();
    let mut streaming = false;
    for p in &m.parts {
        if let ChatcnPart::Text { text: t, state } = p {
            text.push_str(t);
            streaming |= *state == TextState::Streaming;
        }
    }
    (text, streaming)
}

/// A receipt chat being built: the input is the caller's (`value`) or its own (`default_value`).
#[must_use]
pub struct ReceiptChat {
    messages: Value<Vec<ChatcnMessage>>,
    status: Value<ReceiptStatus>,
    error: Value<String>,
    meta: Rc<dyn Fn(&ChatcnMessage) -> ReceiptMeta>,
    on_send: Option<Callback<String>>,
    on_stop: Option<Callback<()>>,
    on_retry: Option<Callback<()>>,
    title: String,
    feed: ReceiptFeed,
    barcode: bool,
    value: Bind<String>,
    disabled: Value<bool>,
    labels: ReceiptChatLabels,
}

/// A receipt chat over `messages` (a value or a closure).
pub fn receipt_chat<M>(messages: impl IntoValue<Vec<ChatcnMessage>, M>) -> ReceiptChat {
    ReceiptChat {
        messages: messages.into_value(),
        status: Value::Fixed(ReceiptStatus::Ready),
        error: Value::Fixed(String::new()),
        meta: Rc::new(|_| ReceiptMeta::default()),
        on_send: None,
        on_stop: None,
        on_retry: None,
        title: "Receipt".to_owned(),
        feed: ReceiptFeed::Stepper,
        barcode: true,
        value: Bind::default_value(String::new()),
        disabled: Value::Fixed(false),
        labels: ReceiptChatLabels::default(),
    }
}

impl ReceiptChat {
    /// Where the chat is (a value or a closure).
    pub fn status<M>(mut self, v: impl IntoValue<ReceiptStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }

    /// What went wrong and how to fix it (a value or a closure).
    pub fn error<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.error = v.into_value();
        self
    }

    /// The foot of each message's receipt.
    pub fn meta(mut self, f: impl Fn(&ChatcnMessage) -> ReceiptMeta + 'static) -> Self {
        self.meta = Rc::new(f);
        self
    }

    /// Send the input.
    pub fn on_send(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }

    /// Stop printing.
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }

    /// Retry after an error.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Printed at the head of every receipt.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// How the paper moves.
    pub fn feed(mut self, feed: ReceiptFeed) -> Self {
        self.feed = feed;
        self
    }

    /// The barcode at the foot.
    pub fn barcode(mut self, on: bool) -> Self {
        self.barcode = on;
        self
    }

    /// The input is the caller's, both ways.
    pub fn value(mut self, v: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(v);
        self
    }

    /// The input starts with `v`, kept by the chat.
    pub fn default_value(mut self, v: impl Into<String>) -> Self {
        self.value = self.value.with_default(v.into());
        self
    }

    /// Hears every change of the input.
    pub fn on_value_change(mut self, f: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// The input is disabled (a value or a closure).
    pub fn disabled<M>(mut self, v: impl IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: ReceiptChatLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// A torn edge: a row of small teeth, pointing up or down, in the paper's colour.
fn torn(c: ChatcnHandle, down: bool) -> Div {
    div()
        .named("receipt-chat-torn")
        .aria_hidden(true)
        .height(5.0)
        .width(pct(100.0))
        .overflow(Overflow::Hidden)
        .display(Display::Flex)
        .align_items(if down { Align::Start } else { Align::End })
        .children((0..60).map(move |_| {
            div()
                .size(7.0)
                .flex_shrink(0.0)
                .margin_top(if down { -3.5 } else { 0.0 })
                .margin_bottom(if down { 0.0 } else { -3.5 })
                .rotate(45.0)
                .background(move || c.get().surface)
        }))
}

/// A dashed rule across the paper.
fn dashed(c: ChatcnHandle) -> Div {
    div()
        .aria_hidden(true)
        .height(1.0)
        .margin_y(6.0)
        .overflow(Overflow::Hidden)
        .display(Display::Flex)
        .gap(3.0)
        .children((0..80).map(move |_| {
            div()
                .width(3.0)
                .height(1.0)
                .flex_shrink(0.0)
                .background(move || c.get().fg_subtle)
        }))
}

/// A line with words on the left and a figure on the right.
fn two(c: ChatcnHandle, left: String, right: String, strong: bool, muted: bool) -> Div {
    div()
        .named("receipt-chat-row")
        .display(Display::Flex)
        .justify_content(Justify::Between)
        .gap(12.0)
        .font_weight(if strong { 700 } else { 400 })
        .text_color(move || if muted { c.get().fg_subtle } else { c.get().fg })
        .child(gui::text(left).min_width(0.0).flex_shrink(1.0))
        .child(gui::text(right).flex_shrink(0.0).tabular_nums(true))
}

/// A foot row whose value follows `right`.
fn two_bound(c: ChatcnHandle, left: &'static str, right: impl Fn() -> String + 'static) -> Div {
    div()
        .named("receipt-chat-row")
        .display(Display::Flex)
        .justify_content(Justify::Between)
        .gap(12.0)
        .text_color(move || c.get().fg)
        .child(gui::text(left).min_width(0.0).flex_shrink(1.0))
        .child(text_bound(right).flex_shrink(0.0).tabular_nums(true))
}

/// One receipt: head, lines, foot, barcode, torn edges.
#[expect(clippy::too_many_arguments, reason = "the parts of one receipt, passed down once")]
fn receipt(
    c: ChatcnHandle,
    number: Computed<usize>,
    message: Computed<ChatcnMessage>,
    meta: Computed<ReceiptMeta>,
    title: String,
    labels: ReceiptChatLabels,
    show_barcode: bool,
    smooth: bool,
) -> Div {
    let no = move || format!("No. {:04}", number.get());
    let name = move || Some(format!("Receipt {:04}", number.get()));
    let streaming = Computed::new(move || message.with(|m| printed(m).1));
    let lines = Computed::new(move || {
        message.with(|m| {
            let (text, s) = printed(m);
            receipt_lines(&text, s)
        })
    });
    // Cut: once it stops streaming here it lifts and leans; one done at mount stays where it is.
    let cut = Signal::new(false);
    let _cut = gui::watch(move || streaming.get(), move |s, _| cut.set(!*s));
    let id = Computed::new(move || message.with(|m| m.id.clone()));
    let head_meta = no;
    div()
        .named("receipt-chat-receipt")
        .role(AriaRole::Article)
        .aria_label(name)
        .align_self(Align::Center)
        .width(pct(80.0))
        .max_width(300.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .translate_y(move || if cut.get() && !motion::reduced() { -10.0 } else { 0.0 })
        .rotate(move || if cut.get() && !motion::reduced() { -0.6 } else { 0.0 })
        .transition(Properties::TRANSFORM)
        .duration_ms(move || if smooth || cut.get() { 300.0 } else { 0.0 })
        .ease(motion::EASE_OUT)
        .child(torn(c, false))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .padding_x(20.0)
                .padding_y(14.0)
                .background(move || c.get().surface)
                .font_family(move || c.mono())
                .text_size(12.5)
                .line_height(LineHeight::Px(20.0))
                .text_color(move || c.get().fg)
                .child(
                    gui::text(title)
                        .named("receipt-chat-title")
                        .align_self(Align::Center)
                        .font_weight(700),
                )
                .child(
                    text_bound(move || match meta.with(|m| m.time.clone()) {
                        Some(t) => format!("{} · {t}", head_meta()),
                        None => head_meta(),
                    })
                    .align_self(Align::Center)
                    .text_color(move || c.get().fg_subtle),
                )
                .child(dashed(c))
                .child(each(
                    move || lines.get().into_iter().enumerate().collect::<Vec<_>>(),
                    |(i, _)| *i,
                    move |row| {
                        gui::component::dynamic_view(
                            move || row.with_item(|(_, l)| l.clone()),
                            move |l| match l.clone() {
                                ReceiptLine::Text(t) => gui::text(t).named("receipt-chat-text").into_element(),
                                ReceiptLine::Head(a, b) => two(c, a, b, false, true).into_element(),
                                ReceiptLine::Row(a, b) => two(c, a, b, false, false).into_element(),
                                ReceiptLine::Total(a, b) => div()
                                    .child(dashed(c).margin_y(2.0))
                                    .child(two(c, a, b, true, false))
                                    .into_element(),
                                ReceiptLine::Gap => div().height(10.0).into_element(),
                            },
                        )
                    },
                ))
                .child(show(
                    move || !streaming.get(),
                    move || {
                        let stopped = labels.stopped.clone();
                        div()
                            .named("receipt-chat-foot")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .text_size(11.5)
                            .text_color(move || c.get().fg_muted)
                            .child(dashed(c))
                            .child(show(
                                move || meta.with(|m| m.stopped),
                                move || {
                                    gui::text(stopped.clone())
                                        .font_weight(700)
                                        .text_color(move || c.get().fg)
                                },
                            ))
                            .child(show(
                                move || meta.with(|m| m.model.is_some()),
                                move || {
                                    two_bound(c, "Model", move || meta.with(|m| m.model.clone().unwrap_or_default()))
                                },
                            ))
                            .child(show(
                                move || meta.with(|m| m.tokens.is_some()),
                                move || {
                                    two_bound(c, "Tokens", move || meta.with(|m| m.tokens.unwrap_or(0).to_string()))
                                },
                            ))
                            .child(show(
                                move || meta.with(|m| m.duration_ms.is_some()),
                                move || {
                                    two_bound(c, "Time", move || {
                                        let ms = meta.with(|m| m.duration_ms.unwrap_or(0));
                                        format!("{}.{} s", ms / 1000, (ms % 1000) / 100)
                                    })
                                },
                            ))
                            .when(show_barcode, |d| {
                                // The bars follow the id, built for each one it takes.
                                d.child(gui::component::dynamic_view(
                                    move || id.get(),
                                    move |id| {
                                        div()
                                            .named("receipt-chat-barcode")
                                            .aria_hidden(true)
                                            .align_self(Align::Center)
                                            .margin_top(12.0)
                                            .height(26.0)
                                            .display(Display::Flex)
                                            .gap(1.0)
                                            .children(barcode(id).into_iter().map(move |w| {
                                                div()
                                                    .width(f32::from(w))
                                                    .height(pct(100.0))
                                                    .background(move || c.get().fg)
                                            }))
                                            .into_element()
                                    },
                                ))
                            })
                    },
                )),
        )
        .child(show(move || !streaming.get(), move || torn(c, true)))
}

impl IntoElement for ReceiptChat {
    fn into_element(self) -> Element {
        let Self {
            messages,
            status,
            error,
            meta,
            on_send,
            on_stop,
            on_retry,
            title,
            feed,
            barcode: show_barcode,
            value,
            disabled,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let msgs = messages.clone();
            let all = Computed::new(move || crate::read(&msgs));
            let st = status.clone();
            let status = Computed::new(move || crate::read(&st));
            let off = disabled.clone();
            let off = Computed::new(move || crate::read(&off));
            let model = once::use_model(value.clone());
            let field = TextField::new(gui::untrack(|| model.get()).unwrap_or_default());
            // The model follows typing; a value the caller sets reaches the field.
            let _typed = gui::watch(
                move || field.text(),
                move |t, _| {
                    if model.get_untracked().as_deref() != Some(t.as_str()) {
                        model.set(t.clone());
                    }
                },
            );
            let _set = gui::watch(
                move || model.get().unwrap_or_default(),
                move |v, _| {
                    if field.text() != *v {
                        field.set_text(v.clone());
                    }
                },
            );
            let busy = move || matches!(status.get(), ReceiptStatus::Submitted | ReceiptStatus::Streaming);
            let send = {
                let on_send = on_send.clone();
                move || {
                    let text = field.text();
                    if text.trim().is_empty() || off.get_untracked() || gui::untrack(busy) {
                        return;
                    }
                    call(on_send.as_ref(), text.trim().to_owned());
                    field.set_text(String::new());
                }
            };
            let stop = {
                let on_stop = on_stop.clone();
                move || call(on_stop.as_ref(), ())
            };
            // The finished answer is said once.
            let said = Signal::new(String::new());
            let _done = gui::watch(
                move || status.get(),
                move |now, before| {
                    if *now == ReceiptStatus::Ready && *before == ReceiptStatus::Streaming {
                        let text = all.with(|m| {
                            m.iter()
                                .rev()
                                .find(|m| m.role == Role::Assistant)
                                .map(|m| printed(m).0)
                                .unwrap_or_default()
                        });
                        said.set(text);
                    }
                },
            );
            let meta_of = meta.clone();
            let smooth = feed == ReceiptFeed::Smooth;
            let (title_r, labels_r) = (title.clone(), labels.clone());
            let thread = div()
                .named("receipt-chat-thread")
                .role(AriaRole::Log)
                .aria_label("Receipts".to_owned())
                .flex_grow(1.0)
                .min_height(0.0)
                .overflow_y(Overflow::Scroll)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .justify_content(Justify::End)
                .gap(16.0)
                .padding(16.0)
                .child(each(
                    move || {
                        all.with(|m| {
                            let mut n = 0_usize;
                            m.iter()
                                .map(|msg| {
                                    if msg.role == Role::Assistant {
                                        n = n.saturating_add(1);
                                    }
                                    (msg.id.clone(), n)
                                })
                                .collect::<Vec<_>>()
                        })
                    },
                    |(id, _)| id.clone(),
                    move |row| {
                        let id = row.key();
                        let number = Computed::new(move || row.with_item(|(_, n)| *n));
                        let message = Computed::new(move || {
                            all.with(|m| m.iter().find(|x| x.id == id).cloned())
                                .unwrap_or_else(|| ChatcnMessage::new("", Role::User))
                        });
                        let meta_of = meta_of.clone();
                        let meta = Computed::new(move || message.with(|m| meta_of(m)));
                        let (title, labels) = (title_r.clone(), labels_r.clone());
                        gui::component::dynamic_view(
                            move || message.with(|m| m.role == Role::User),
                            move |user| {
                                if *user {
                                    div()
                                        .named("receipt-chat-user")
                                        .align_self(Align::End)
                                        .max_width(pct(80.0))
                                        .padding_x(14.0)
                                        .padding_y(10.0)
                                        .radius(move || c.get().radius.xl)
                                        .background(move || c.get().fill)
                                        .text_size(14.0)
                                        .child(text_bound(move || message.with(|m| m.text())))
                                        .into_element()
                                } else {
                                    receipt(
                                        c,
                                        number,
                                        message,
                                        meta,
                                        title.clone(),
                                        labels.clone(),
                                        show_barcode,
                                        smooth,
                                    )
                                    .into_element()
                                }
                            },
                        )
                    },
                ));
            let (empty_words, thinking_words, retry_words) =
                (labels.empty.clone(), labels.thinking.clone(), labels.retry.clone());
            let retry = on_retry.clone();
            let err = error.clone();
            let slot = div()
                .named("receipt-chat-slot-area")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::Center)
                .gap(8.0)
                .padding_x(16.0)
                .child(show(
                    move || all.with(Vec::is_empty) && status.get() == ReceiptStatus::Ready,
                    move || {
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Center)
                            .gap(16.0)
                            .width(pct(100.0))
                            .child(
                                gui::text(empty_words.clone())
                                    .named("receipt-chat-empty")
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_muted),
                            )
                            // The end of the roll in the slot.
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .width(pct(80.0))
                                    .child(torn(c, false))
                                    .child(div().height(8.0).background(move || c.get().surface)),
                            )
                    },
                ))
                .child(
                    div()
                        .named("receipt-chat-slot")
                        .aria_hidden(true)
                        .width(pct(100.0))
                        .height(10.0)
                        .radius(5.0)
                        .padding_x(8.0)
                        .padding_y(4.0)
                        .background(move || c.get().fill_active)
                        .child(div().height(2.0).radius(1.0).background(move || c.get().bg)),
                )
                .child(show(
                    move || status.get() == ReceiptStatus::Submitted,
                    move || {
                        gui::text(thinking_words.clone())
                            .named("receipt-chat-thinking")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(show(
                    move || status.get() == ReceiptStatus::Error,
                    move || {
                        let (retry, err, words) = (retry.clone(), err.clone(), retry_words.clone());
                        div()
                            .named("receipt-chat-error")
                            .role(AriaRole::Alert)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .width(pct(100.0))
                            .text_size(12.0)
                            .icon_size(14.0)
                            .text_color(move || c.get().fg_muted)
                            .child(icon(Icon::CircleAlert).text_color(move || c.get().status.red.fg))
                            .child(text_bound(move || crate::read(&err)).flex_grow(1.0).min_width(0.0))
                            .when(retry.is_some(), |d| {
                                d.child(
                                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                                        .named("receipt-chat-retry")
                                        .icon_start(icon(Icon::RotateCcw))
                                        .child(words)
                                        .on_click(move |_| call(retry.as_ref(), ())),
                                )
                            })
                    },
                ));
            let send_click = send.clone();
            let stop_click = stop.clone();
            let (send_name, stop_name) = (labels.send.clone(), labels.stop.clone());
            let bi = Interaction::new();
            let composer = div()
                .named("receipt-chat-composer")
                .display(Display::Flex)
                .align_items(Align::End)
                .gap(8.0)
                .margin(12.0)
                .padding(6.0)
                .padding_left(14.0)
                .radius(24.0)
                .background(move || c.get().fill)
                .child(
                    gui::text_input(&field)
                        .named("receipt-chat-input")
                        .multiline()
                        .placeholder(labels.placeholder.clone())
                        .read_only(move || off.get())
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .min_height(36.0)
                        .padding_y(8.0)
                        .text_size(14.0)
                        .on_key_down(move |ev| {
                            if ev.is(NamedKey::Enter) && !ev.modifiers.shift {
                                send();
                                true
                            } else if ev.is(NamedKey::Escape) && gui::untrack(busy) {
                                stop();
                                true
                            } else {
                                false
                            }
                        }),
                )
                .child(
                    div()
                        .named("receipt-chat-send")
                        .interaction(bi)
                        .role(AriaRole::Button)
                        .focusable()
                        .aria_label(move || Some(if busy() { stop_name.clone() } else { send_name.clone() }))
                        .unavailable(move || off.get() || (!busy() && field.with_value(|t| t.trim().is_empty())))
                        .size(32.0)
                        .flex_shrink(0.0)
                        .hit_slop(6.0)
                        .radius(16.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .icon_size(16.0)
                        .cursor(Cursor::Pointer)
                        .background(move || Some(if busy() { c.get().fg } else { c.get().fill_active }))
                        .text_color(move || if busy() { c.get().bg } else { c.get().fg_muted })
                        .ring(move || bi.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| if gui::untrack(busy) { stop_click() } else { send_click() })
                        .child(gui::component::dynamic_view(busy, move |b| {
                            if *b {
                                div()
                                    .size(10.0)
                                    .radius(2.0)
                                    .background(move || c.get().bg)
                                    .into_element()
                            } else {
                                icon(Icon::ArrowUp).into_element()
                            }
                        })),
                );
            div()
                .named("receipt-chat")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .size(pct(100.0))
                .min_height(0.0)
                .on_key_down({
                    let stop = on_stop.clone();
                    move |ev| {
                        if ev.is(NamedKey::Escape) && gui::untrack(busy) {
                            call(stop.as_ref(), ());
                            true
                        } else {
                            false
                        }
                    }
                })
                .child(thread)
                .child(slot)
                .child(composer)
                .child(
                    div()
                        .named("receipt-chat-said")
                        .role(AriaRole::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || Some(said.get()).filter(|w| !w.is_empty()))
                        .position(Position::Absolute)
                        .size(1.0)
                        .opacity(0.0)
                        .pass_through(),
                )
        })
        .into_element()
    }
}
