//! Compaction marker: where a thread was compacted. One quiet line across the conversation, the label at its
//! centre: while compacting, a shimmering "Summarizing 31 earlier messages"; once done, "Earlier messages
//! summarized", the count and before to after tokens beside a 40 px meter whose old fill stays as a ghost while the
//! new one settles to its level, once, over 300 ms (history that mounts summarized shows the new level at once). The
//! line is a button that opens the summary below it, with a start rule, its paragraphs, the caret while it is still
//! written, and a link back to the kept messages. A failure says what to do next and offers a retry.
//!
//! The marker is a button with `aria-expanded`; the closed summary is out of the tree. Tokens are read as words
//! ("182k to 24k tokens"); the meter is decoration. A failure is an `alert`. The summary opens over 200 ms with a
//! fade; reduced motion removes both and keeps the shimmer still.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Div, Element, Icon, Live, Model, Role, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use crate::conversation::parts::call;
use crate::conversation::streaming_caret::{StreamingCaretProps, streaming_caret};
use crate::conversation::system_notice::notice_action;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where the compaction is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CompactionStatus {
    /// The summary is being made.
    Compacting,
    /// Summarized.
    #[default]
    Done,
    /// It failed.
    Error,
}

/// Tokens as the marker writes them: `182400` is "182k", `6100` is "6.1k", `900` is "900".
#[must_use]
pub fn format_tokens(n: u64) -> String {
    if n < 1_000 {
        n.to_string()
    } else if n < 10_000 {
        let tenths = n.saturating_add(50) / 100;
        let (whole, tenth) = (tenths / 10, tenths % 10);
        if tenth == 0 {
            format!("{whole}k")
        } else {
            format!("{whole}.{tenth}k")
        }
    } else if n < 1_000_000 {
        format!("{}k", n.saturating_add(500) / 1_000)
    } else {
        let tenths = n.saturating_add(50_000) / 100_000;
        let (whole, tenth) = (tenths / 10, tenths % 10);
        if tenth == 0 {
            format!("{whole}M")
        } else {
            format!("{whole}.{tenth}M")
        }
    }
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CompactionMarkerLabels {
    /// While compacting, before the count ("Summarizing").
    pub compacting: String,
    /// Once done.
    pub done: String,
    /// On a failure.
    pub error: String,
    /// What to do after a failure.
    pub error_hint: String,
    /// The retry.
    pub retry: String,
    /// The link back to the kept messages.
    pub show_originals: String,
}

impl Default for CompactionMarkerLabels {
    fn default() -> Self {
        Self {
            compacting: "Summarizing".to_owned(),
            done: "Earlier messages summarized".to_owned(),
            error: "Could not summarize earlier messages".to_owned(),
            error_hint: "The thread is near its limit, so retry before you send more.".to_owned(),
            retry: "Retry summary".to_owned(),
            show_originals: "Show original messages".to_owned(),
        }
    }
}

impl CompactionMarkerLabels {
    setters!(
        compacting: String,
        done: String,
        error: String,
        error_hint: String,
        retry: String,
        show_originals: String,
    );
}

/// What a compaction marker shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct CompactionMarkerProps {
    /// Compacting, done or failed (a value or a closure).
    pub status: Value<CompactionStatus>,
    /// How many messages the summary replaces (a value or a closure).
    pub messages: Value<usize>,
    /// Tokens before, after and the limit; the meter needs all three (a value or a closure).
    pub tokens: Value<Option<(u64, u64, u64)>>,
    /// The summary's paragraphs (a value or a closure).
    pub summary: Value<Vec<String>>,
    /// The summary is still being written (a value or a closure).
    pub streaming: Value<bool>,
    /// Every string.
    pub labels: CompactionMarkerLabels,
    /// Retry after a failure.
    pub on_retry: Option<Callback<()>>,
    /// Show the kept messages.
    pub on_show_originals: Option<Callback<()>>,
}

impl Default for CompactionMarkerProps {
    fn default() -> Self {
        Self {
            status: Value::Fixed(CompactionStatus::Done),
            messages: Value::Fixed(0),
            tokens: Value::Fixed(None),
            summary: Value::Fixed(Vec::new()),
            streaming: Value::Fixed(false),
            labels: CompactionMarkerLabels::default(),
            on_retry: None,
            on_show_originals: None,
        }
    }
}

impl CompactionMarkerProps {
    setters!(labels: CompactionMarkerLabels);

    /// Set [`status`](Self::status): a value or a closure.
    #[must_use]
    pub fn status<M>(mut self, status: impl IntoValue<CompactionStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Set [`messages`](Self::messages): a value or a closure.
    #[must_use]
    pub fn messages<M>(mut self, messages: impl IntoValue<usize, M>) -> Self {
        self.messages = messages.into_value();
        self
    }

    /// Set [`tokens`](Self::tokens) as `(before, after, limit)`: a value or a closure.
    #[must_use]
    pub fn tokens<M>(mut self, tokens: impl IntoValue<Option<(u64, u64, u64)>, M>) -> Self {
        self.tokens = tokens.into_value();
        self
    }

    /// Set [`summary`](Self::summary): a value or a closure.
    #[must_use]
    pub fn summary<M>(mut self, summary: impl IntoValue<Vec<String>, M>) -> Self {
        self.summary = summary.into_value();
        self
    }

    /// Set [`streaming`](Self::streaming): a value or a closure.
    #[must_use]
    pub fn streaming<M>(mut self, streaming: impl IntoValue<bool, M>) -> Self {
        self.streaming = streaming.into_value();
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_show_originals`](Self::on_show_originals).
    #[must_use]
    pub fn on_show_originals(mut self, f: impl Fn() + 'static) -> Self {
        self.on_show_originals = Some(Callback::new(move |()| f()));
        self
    }
}

/// A compaction marker being built: open is the caller's (`open`) or its own (`default_open`).
#[must_use]
pub struct CompactionMarker {
    props: CompactionMarkerProps,
    open: Bind<bool>,
}

/// A compaction marker.
pub fn compaction_marker(props: CompactionMarkerProps) -> CompactionMarker {
    CompactionMarker {
        props,
        open: Bind::default_value(false),
    }
}

impl CompactionMarker {
    /// Whether the summary is open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The summary starts open (or not), kept by the marker.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every change of the open state.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }
}

/// A hairline that takes the rest of its side.
fn hairline(c: ChatcnHandle) -> Div {
    div()
        .aria_hidden(true)
        .height(1.0)
        .min_width(16.0)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .background(move || c.get().border)
}

/// "N earlier messages" / "N messages".
fn messages_word(n: usize, earlier: bool) -> String {
    let e = if earlier { " earlier" } else { "" };
    if n == 1 {
        format!("1{e} message")
    } else {
        format!("{n}{e} messages")
    }
}

/// The meter: the old fill as a ghost, the new one settling to its level.
fn meter(c: ChatcnHandle, ghost: impl Fn() -> f32 + 'static, level: impl Fn() -> f32 + 'static) -> Div {
    const W: f32 = 40.0;
    div()
        .named("compaction-meter")
        .aria_hidden(true)
        .position(Position::Relative)
        .flex_shrink(0.0)
        .width(W)
        .height(4.0)
        .radius(2.0)
        .overflow(Overflow::Hidden)
        .background(move || c.get().fill_active)
        .child(
            div()
                .named("compaction-meter-ghost")
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .height(4.0)
                .radius(2.0)
                .opacity(0.5)
                .width(move || W * ghost().clamp(0.0, 1.0))
                .background(move || c.get().fg_faint),
        )
        .child(
            div()
                .named("compaction-meter-fill")
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .height(4.0)
                .radius(2.0)
                .width(move || W * level().clamp(0.0, 1.0))
                .background(move || c.get().fg)
                .transition(Properties::WIDTH)
                .duration_ms(move || if motion::reduced() { 0.0 } else { 300.0 })
                .ease(motion::EASE_IN_OUT),
        )
}

#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "a token share for a 40 px bar"
)]
fn share(n: u64, limit: u64) -> f32 {
    if limit == 0 {
        0.0
    } else {
        (n as f64 / limit as f64) as f32
    }
}

impl IntoElement for CompactionMarker {
    fn into_element(self) -> Element {
        let Self { props, open } = self;
        once::component(move || {
            let c = use_chatcn();
            let CompactionMarkerProps {
                status,
                messages,
                tokens,
                summary,
                streaming,
                labels,
                on_retry,
                on_show_originals,
            } = props;
            let open = once::use_model(open);
            let status = gui::Computed::new(move || crate::read(&status));
            let messages = gui::Computed::new(move || crate::read(&messages));
            let tokens = gui::Computed::new(move || crate::read(&tokens));
            let summary = gui::Computed::new(move || crate::read(&summary));
            let streaming = gui::Computed::new(move || crate::read(&streaming));
            let is_open = move || open.get().unwrap_or(false);
            let (compacting_word, done_word) = (labels.compacting.clone(), labels.done.clone());
            let ghost = move || tokens.get().map_or(0.0, |(before, _, limit)| share(before, limit));
            let level = move || {
                tokens.get().map_or(0.0, |(before, after, limit)| {
                    share(
                        if status.get() == CompactionStatus::Compacting {
                            before
                        } else {
                            after
                        },
                        limit,
                    )
                })
            };
            let token_words = move || {
                tokens.get().map(|(before, after, _)| {
                    if status.get() == CompactionStatus::Compacting {
                        format!("{} tokens", format_tokens(before))
                    } else {
                        format!("{} → {} tokens", format_tokens(before), format_tokens(after))
                    }
                })
            };
            let spoken = move || {
                tokens.get().map(|(before, after, _)| {
                    if status.get() == CompactionStatus::Compacting {
                        format!("{} tokens", format_tokens(before))
                    } else {
                        format!("{} to {} tokens", format_tokens(before), format_tokens(after))
                    }
                })
            };
            let line = dynamic_line(c, status, move |s| match s {
                CompactionStatus::Compacting => {
                    let word = compacting_word.clone();
                    div()
                        .named("compaction-marker-label")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || {
                            Some(
                                [
                                    Some(format!("{word} {}", messages_word(messages.get(), true))),
                                    spoken(),
                                ]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>()
                                .join(", "),
                            )
                        })
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .column_gap(8.0)
                        .min_height(32.0)
                        .padding_x(8.0)
                        .child({
                            let word = compacting_word.clone();
                            let t = text_bound(move || format!("{word} {}", messages_word(messages.get(), true)))
                                .font_weight(500)
                                .text_color(move || c.get().fg_muted);
                            if motion::reduced() {
                                t
                            } else {
                                t.shimmer(motion::shimmer())
                            }
                        })
                        .child(tokens_view(c, tokens, ghost, level, token_words))
                        .into_element()
                }
                CompactionStatus::Done => {
                    let i = Interaction::new();
                    let word = done_word.clone();
                    let label_word = done_word.clone();
                    div()
                        .named("compaction-marker-trigger")
                        .interaction(i)
                        .role(Role::Button)
                        .focusable()
                        .aria_expanded(move || Some(is_open()))
                        .aria_label(move || {
                            Some(
                                [
                                    Some(label_word.clone()),
                                    Some(messages_word(messages.get(), false)),
                                    spoken(),
                                ]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>()
                                .join(", "),
                            )
                        })
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .column_gap(8.0)
                        .min_height(32.0)
                        .padding_x(8.0)
                        .radius(move || c.get().radius.md)
                        .cursor(Cursor::Pointer)
                        .background(move || i.hovered().then(|| c.get().fill_hover))
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| open.set(!is_open()))
                        .child(text(word).font_weight(500).text_color(move || c.get().fg_muted))
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .text_color(move || c.get().fg_subtle)
                                .child(text_bound(move || messages_word(messages.get(), false)).tabular_nums(true))
                                .child(show(
                                    move || tokens.get().is_some(),
                                    move || {
                                        div()
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .gap(8.0)
                                            .child(text("·"))
                                            .child(tokens_view(c, tokens, ghost, level, token_words))
                                    },
                                ))
                                .child(
                                    icon(Icon::ChevronDown)
                                        .size(14.0)
                                        .rotate(move || if is_open() { 180.0 } else { 0.0 }),
                                ),
                        )
                        .into_element()
                }
                CompactionStatus::Error => {
                    let (err, retry_label) = (labels.error.clone(), labels.retry.clone());
                    let on_retry = on_retry.clone();
                    div()
                        .named("compaction-marker-error")
                        .role(Role::Alert)
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .gap(8.0)
                        .min_height(32.0)
                        .padding_x(8.0)
                        .icon_size(14.0)
                        .child(icon(Icon::CircleAlert).text_color(move || c.get().status.red.fg))
                        .child(text(err).font_weight(500).text_color(move || c.get().fg_muted))
                        .when(on_retry.is_some(), |d| {
                            d.child(
                                button(ButtonVariant::Outline, ButtonSize::Xs)
                                    .named("compaction-marker-retry")
                                    .icon_start(icon(Icon::RotateCcw))
                                    .child(retry_label)
                                    .on_click(move |_| call(on_retry.as_ref(), ())),
                            )
                        })
                        .into_element()
                }
            });
            let hint = labels.error_hint.clone();
            let originals = labels.show_originals;
            div()
                .named("compaction-marker")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .min_width(0.0)
                .text_size(13.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .gap(12.0)
                        .min_height(32.0)
                        .child(hairline(c))
                        .child(line)
                        .child(hairline(c)),
                )
                .child(show(
                    move || status.get() == CompactionStatus::Error,
                    move || {
                        text(hint.clone())
                            .named("compaction-marker-hint")
                            .text_size(12.0)
                            .text_align(TextAlign::Center)
                            .text_color(move || c.get().fg_subtle)
                    },
                ))
                .child(show(
                    move || status.get() == CompactionStatus::Done && is_open(),
                    move || {
                        let originals = originals.clone();
                        let on_show = on_show_originals.clone();
                        div()
                            .named("compaction-summary")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(12.0)
                            .width(pct(100.0))
                            .max_width(480.0)
                            .margin_x(Length::Auto)
                            .padding_top(8.0)
                            .padding_bottom(12.0)
                            .animation(motion::fade_in(motion::DISCLOSE))
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .gap(8.0)
                                    .padding_left(14.0)
                                    .border_left(1.0)
                                    .border_color(move || c.get().border)
                                    .text_size(14.0)
                                    .line_height(LineHeight::Px(20.0))
                                    .text_color(move || c.get().fg_muted)
                                    .child(each(
                                        move || summary.get().into_iter().enumerate().collect::<Vec<_>>(),
                                        |(i, _): &(usize, String)| *i,
                                        move |row| {
                                            let at = row.key();
                                            div()
                                                .named("compaction-summary-paragraph")
                                                .display(Display::Flex)
                                                .flex_wrap(true)
                                                .align_items(Align::End)
                                                .child(text_bound(move || row.with_item(|(_, t)| t.clone())))
                                                .child(show(
                                                    move || {
                                                        streaming.get()
                                                            && summary.with(|s| s.len().saturating_sub(1) == at)
                                                    },
                                                    || streaming_caret(StreamingCaretProps::default().text_size(14.0)),
                                                ))
                                        },
                                    )),
                            )
                            .when(on_show.is_some(), |d| {
                                d.child(
                                    div().padding_left(14.0).text_size(12.0).child(
                                        notice_action(c, "compaction-show-originals", move || originals.clone())
                                            .on_click(move |_| call(on_show.as_ref(), ())),
                                    ),
                                )
                            })
                    },
                ))
        })
        .into_element()
    }
}

/// The label line by status: one kind of subtree per status.
fn dynamic_line(
    _c: ChatcnHandle,
    status: gui::Computed<CompactionStatus>,
    view: impl Fn(CompactionStatus) -> Element + 'static,
) -> gui::component::Dynamic {
    gui::component::dynamic_view(move || status.get(), move |s| view(*s))
}

/// The meter and the token words.
fn tokens_view(
    c: ChatcnHandle,
    tokens: gui::Computed<Option<(u64, u64, u64)>>,
    ghost: impl Fn() -> f32 + Copy + 'static,
    level: impl Fn() -> f32 + Copy + 'static,
    words: impl Fn() -> Option<String> + 'static,
) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .tabular_nums(true)
        .text_color(move || c.get().fg_subtle)
        .child(show(move || tokens.get().is_some(), move || meter(c, ghost, level)))
        .child(text_bound(move || words().unwrap_or_default()).aria_hidden(true))
}
