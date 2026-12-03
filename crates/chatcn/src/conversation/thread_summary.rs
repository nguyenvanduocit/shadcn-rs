//! Thread summary: a catch-up card for long threads. Summary points, key decisions, open questions (the amber
//! needs-you tone with a question mark) and files touched (A, M, D, R letters with a hidden word), each with a Jump
//! to link back into the thread. Collapsed it shows the first three points and a footer counting what is hidden;
//! with `new_messages` and `on_regenerate` the footer offers Update. Loading shows static bars at the size of three
//! points; streaming appends points in place with the caret on the newest and keeps the card at its natural
//! height; an error is an alert with Retry; nothing to summarize says so.
//!
//! The card is a labelled region and each list a labelled group under its heading. Jump to links appear on hover,
//! stay focusable, and show on focus. Expanding and collapsing is instant (the engine measures no heights to
//! animate); Jump to links reveal instantly.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, Live, Model, Role, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::conversation::parts::{call, glyph, icon_button};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A point of the summary, a decision or an open question.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct SummaryPoint {
    /// The point, in one sentence.
    pub text: String,
    /// The message it comes from: adds Jump to.
    pub message_id: Option<String>,
}

impl SummaryPoint {
    /// A point saying `text`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            message_id: None,
        }
    }

    /// From message `id`.
    #[must_use]
    pub fn at(mut self, id: impl Into<String>) -> Self {
        self.message_id = Some(id.into());
        self
    }
}

/// How a file changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileChange {
    /// A, green.
    Added,
    /// M, amber.
    Modified,
    /// D, red.
    Deleted,
    /// R, blue.
    Renamed,
}

impl FileChange {
    fn letter(self) -> &'static str {
        match self {
            Self::Added => "A",
            Self::Modified => "M",
            Self::Deleted => "D",
            Self::Renamed => "R",
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Modified => "modified",
            Self::Deleted => "deleted",
            Self::Renamed => "renamed",
        }
    }
}

/// A file the thread touched.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct SummaryFile {
    /// Its path.
    pub path: String,
    /// How it changed.
    pub status: Option<FileChange>,
    /// The message it comes from: adds Jump to.
    pub message_id: Option<String>,
}

impl SummaryFile {
    /// The file at `path`, changed as `status` says.
    #[must_use]
    pub fn new(path: impl Into<String>, status: Option<FileChange>) -> Self {
        Self {
            path: path.into(),
            status,
            message_id: None,
        }
    }

    /// From message `id`.
    #[must_use]
    pub fn at(mut self, id: impl Into<String>) -> Self {
        self.message_id = Some(id.into());
        self
    }
}

/// Where the summary is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ThreadSummaryStatus {
    /// Reading the thread: static bars.
    Loading,
    /// Writing: points append in place.
    Streaming,
    /// Written.
    #[default]
    Done,
    /// It could not be written.
    Error,
}

/// What a summary card shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ThreadSummaryProps {
    /// The summary's points.
    pub summary: Vec<SummaryPoint>,
    /// Key decisions.
    pub decisions: Vec<SummaryPoint>,
    /// Open questions.
    pub questions: Vec<SummaryPoint>,
    /// Files touched.
    pub files: Vec<SummaryFile>,
    /// Where it is.
    pub status: ThreadSummaryStatus,
    /// The title.
    pub title: String,
    /// Quiet detail after the title.
    pub meta: Option<String>,
    /// What loading says.
    pub loading_text: String,
    /// What an error says.
    pub error_text: String,
    /// What an empty summary says.
    pub empty_text: String,
    /// Messages since it was written.
    pub new_messages: u64,
    /// Points shown while collapsed.
    pub collapsed_count: usize,
}

impl Default for ThreadSummaryProps {
    fn default() -> Self {
        Self {
            summary: Vec::new(),
            decisions: Vec::new(),
            questions: Vec::new(),
            files: Vec::new(),
            status: ThreadSummaryStatus::Done,
            title: "Catch up".to_owned(),
            meta: None,
            loading_text: "Reading the thread".to_owned(),
            error_text: "Could not summarize this thread. Try again.".to_owned(),
            empty_text: "Nothing to summarize yet.".to_owned(),
            new_messages: 0,
            collapsed_count: 3,
        }
    }
}

impl ThreadSummaryProps {
    setters!(
        summary: Vec<SummaryPoint>,
        decisions: Vec<SummaryPoint>,
        questions: Vec<SummaryPoint>,
        files: Vec<SummaryFile>,
        status: ThreadSummaryStatus,
        title: String,
        meta: Option<String>,
        loading_text: String,
        error_text: String,
        empty_text: String,
        new_messages: u64,
        collapsed_count: usize,
    );

    fn total(&self) -> usize {
        [
            self.summary.len(),
            self.decisions.len(),
            self.questions.len(),
            self.files.len(),
        ]
        .into_iter()
        .fold(0, usize::saturating_add)
    }
}

/// A row of the card: which list and which item; a point is the newest one still being written.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Item {
    Point(Section, SummaryPoint, bool),
    File(SummaryFile),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Section {
    Summary,
    Decisions,
    Questions,
    Files,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::Summary => "Summary",
            Self::Decisions => "Decisions",
            Self::Questions => "Open questions",
            Self::Files => "Files touched",
        }
    }
}

/// The rows of `section` that show: all when open, else those among the first `limit` of the card.
fn rows_of(p: &ThreadSummaryProps, section: Section, open: bool) -> Vec<(usize, Item)> {
    let mut all: Vec<(Section, Item)> = Vec::new();
    let writing = p.status == ThreadSummaryStatus::Streaming;
    let last = p.summary.len().saturating_sub(1);
    all.extend(p.summary.iter().enumerate().map(|(i, x)| {
        (
            Section::Summary,
            Item::Point(Section::Summary, x.clone(), writing && i == last),
        )
    }));
    all.extend(
        p.decisions
            .iter()
            .map(|x| (Section::Decisions, Item::Point(Section::Decisions, x.clone(), false))),
    );
    all.extend(
        p.questions
            .iter()
            .map(|x| (Section::Questions, Item::Point(Section::Questions, x.clone(), false))),
    );
    all.extend(p.files.iter().map(|x| (Section::Files, Item::File(x.clone()))));
    let limit = if open { usize::MAX } else { p.collapsed_count };
    all.into_iter()
        .take(limit)
        .filter(|(s, _)| *s == section)
        .map(|(_, i)| i)
        .enumerate()
        .collect()
}

/// A summary card being built: open is the caller's (`open`) or its own (`default_open`).
#[must_use]
pub struct ThreadSummary {
    props: Value<ThreadSummaryProps>,
    open: Bind<bool>,
    on_jump: Option<Callback<String>>,
    on_regenerate: Option<Callback<()>>,
    on_retry: Option<Callback<()>>,
    on_dismiss: Option<Callback<()>>,
}

/// A catch-up card (its props a value or a closure).
pub fn thread_summary<M>(props: impl IntoValue<ThreadSummaryProps, M>) -> ThreadSummary {
    ThreadSummary {
        props: props.into_value(),
        open: Bind::default_value(false),
        on_jump: None,
        on_regenerate: None,
        on_retry: None,
        on_dismiss: None,
    }
}

impl ThreadSummary {
    /// Whether it is expanded is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// It starts expanded (or not), kept by the card.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every change of the open state.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// Scroll the thread to message `id`.
    pub fn on_jump(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_jump = Some(Callback::new(f));
        self
    }

    /// Shows the regenerate button and Update.
    pub fn on_regenerate(mut self, f: impl Fn() + 'static) -> Self {
        self.on_regenerate = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows Retry on an error.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Shows a close button.
    pub fn on_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Callback::new(move |()| f()));
        self
    }
}

/// The letter tile of a file change, with its hidden word.
fn change_tile(c: ChatcnHandle, change: FileChange) -> Div {
    let tone = move || {
        let s = c.get().status;
        match change {
            FileChange::Added => s.green,
            FileChange::Modified => s.amber,
            FileChange::Deleted => s.red,
            FileChange::Renamed => s.blue,
        }
    };
    div()
        .named("thread-summary-change")
        .aria_label(change.word().to_owned())
        .size(16.0)
        .flex_shrink(0.0)
        .radius(3.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .text_size(10.0)
        .font_weight(600)
        .font_family(move || c.mono())
        .text_color(move || tone().fg)
        .background(move || tone().bg)
        .child(gui::text(change.letter()).aria_hidden(true))
}

/// A path that gives up its directory first: the directory muted and truncating, the name kept.
fn path_view(c: ChatcnHandle, path: &str) -> Div {
    let (dir, name) = match path.rfind('/') {
        Some(at) => (
            path.get(..=at).unwrap_or_default(),
            path.get(at.saturating_add(1)..).unwrap_or_default(),
        ),
        None => ("", path),
    };
    div()
        .display(Display::Flex)
        .min_width(0.0)
        .font_family(move || c.mono())
        .text_size(13.0)
        .child(
            gui::text(dir.to_owned())
                .truncate(true)
                .min_width(0.0)
                .flex_shrink(1.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(gui::text(name.to_owned()).flex_shrink(0.0).nowrap(true))
}

impl IntoElement for ThreadSummary {
    fn into_element(self) -> Element {
        let Self {
            props,
            open,
            on_jump,
            on_regenerate,
            on_retry,
            on_dismiss,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let open = once::use_model(open.clone());
            let status = Computed::new(move || data.with(|p| p.status));
            let streaming = move || status.get() == ThreadSummaryStatus::Streaming;
            // Streaming keeps everything shown at its natural height.
            let expanded = Computed::new(move || open.get().unwrap_or(false) || streaming());
            let body_kind = move || match status.get() {
                ThreadSummaryStatus::Loading => 0_u8,
                ThreadSummaryStatus::Error => 1,
                _ if data.with(|p| p.total() == 0) && !streaming() => 2,
                _ => 3,
            };
            let jump = on_jump.clone();
            let header = div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .padding_x(16.0)
                .padding_top(12.0)
                .child(
                    div().role(Role::Heading).aria_level(2).child(
                        text_bound(move || data.with(|p| p.title.clone()))
                            .font_weight(600)
                            .text_size(14.0),
                    ),
                )
                .child(
                    text_bound(move || data.with(|p| p.meta.clone().unwrap_or_default()))
                        .named("thread-summary-meta")
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .truncate(true)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle),
                )
                .when(on_regenerate.is_some(), |d| {
                    let regen = on_regenerate.clone();
                    d.child(
                        icon_button(
                            c,
                            "thread-summary-regenerate",
                            24.0,
                            || "Regenerate summary".to_owned(),
                            glyph(Icon::RefreshCw),
                        )
                        .unavailable(move || {
                            matches!(
                                status.get(),
                                ThreadSummaryStatus::Loading | ThreadSummaryStatus::Streaming
                            )
                        })
                        .on_click(move |_| call(regen.as_ref(), ())),
                    )
                })
                .when(on_dismiss.is_some(), |d| {
                    let dismiss = on_dismiss.clone();
                    d.child(
                        icon_button(
                            c,
                            "thread-summary-dismiss",
                            24.0,
                            || "Dismiss summary".to_owned(),
                            glyph(Icon::X),
                        )
                        .on_click(move |_| call(dismiss.as_ref(), ())),
                    )
                });
            let retry = on_retry.clone();
            let body = div()
                .padding_x(16.0)
                .padding_y(12.0)
                .child(gui::component::dynamic_view(body_kind, move |k| match k {
                    0 => div()
                        .named("thread-summary-loading")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(data.with_untracked(|p| p.loading_text.clone()))
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .children([0.9_f32, 0.75, 0.6].map(|w| {
                            div()
                                .height(26.0)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .child(
                                    div()
                                        .named("thread-summary-bar")
                                        .aria_hidden(true)
                                        .height(10.0)
                                        .width(pct(w * 100.0))
                                        .radius(5.0)
                                        .background(move || c.get().fill),
                                )
                        }))
                        .into_element(),
                    1 => {
                        let retry = retry.clone();
                        div()
                            .named("thread-summary-error")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .text_size(13.0)
                            .icon_size(14.0)
                            .text_color(move || c.get().fg_muted)
                            .child(icon(Icon::CircleAlert).text_color(move || c.get().status.red.fg))
                            .child(text_bound(move || data.with(|p| p.error_text.clone())).flex_grow(1.0))
                            .when(retry.is_some(), |d| {
                                d.child(
                                    button(ButtonVariant::Outline, ButtonSize::Xs)
                                        .named("thread-summary-retry")
                                        .child("Retry")
                                        .on_click(move |_| call(retry.as_ref(), ())),
                                )
                            })
                            .into_element()
                    }
                    2 => text_bound(move || data.with(|p| p.empty_text.clone()))
                        .named("thread-summary-empty")
                        .text_size(13.0)
                        .text_color(move || c.get().fg_subtle)
                        .into_element(),
                    _ => {
                        let jump = jump.clone();
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(12.0)
                            .children(
                                [Section::Summary, Section::Decisions, Section::Questions, Section::Files]
                                    .map(|s| section(c, data, expanded, s, jump.clone())),
                            )
                            .child(show(streaming, move || {
                                div()
                                    .role(Role::Status)
                                    .aria_live(Live::Polite)
                                    .aria_label("Writing the summary".to_owned())
                                    .size(1.0)
                                    .opacity(0.0)
                            }))
                            .into_element()
                    }
                }));
            let hidden = move || data.with(|p| p.total().saturating_sub(p.collapsed_count));
            let can_regen = on_regenerate.is_some();
            let footer = show(
                move || {
                    body_kind() == 3
                        && !streaming()
                        && (hidden() > 0 || (data.with(|p| p.new_messages) > 0 && can_regen))
                },
                {
                    let regen = on_regenerate;
                    move || {
                        let i = Interaction::new();
                        let regen = regen.clone();
                        div()
                            .named("thread-summary-footer")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .min_height(40.0)
                            .padding_x(16.0)
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                            .child(show(
                                move || hidden() > 0,
                                move || {
                                    div()
                                        .named("thread-summary-toggle")
                                        .interaction(i)
                                        .role(Role::Button)
                                        .focusable()
                                        .aria_expanded(move || Some(expanded.get()))
                                        .flex_grow(1.0)
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .justify_content(Justify::Between)
                                        .height(40.0)
                                        .cursor(Cursor::Pointer)
                                        .icon_size(14.0)
                                        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
                                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                        .on_click(move |_| open.set(!expanded.get_untracked()))
                                        .on_key_down(move |ev| {
                                            if ev.is(gui::NamedKey::Enter) || ev.is(gui::NamedKey::Space) {
                                                open.set(!expanded.get_untracked());
                                                true
                                            } else {
                                                false
                                            }
                                        })
                                        .child(text_bound(move || {
                                            if expanded.get() {
                                                "Show less".to_owned()
                                            } else {
                                                format!("Show {} more", hidden())
                                            }
                                        }))
                                        .child(gui::component::dynamic_view(
                                            move || expanded.get(),
                                            |o| icon(if *o { Icon::ChevronUp } else { Icon::ChevronDown }),
                                        ))
                                },
                            ))
                            .child(show(
                                {
                                    let has = regen.is_some();
                                    move || data.with(|p| p.new_messages) > 0 && has
                                },
                                {
                                    move || {
                                        let regen = regen.clone();
                                        div()
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .gap(8.0)
                                            .margin_left(Length::Auto)
                                            .child(
                                                text_bound(move || {
                                                    let n = data.with(|p| p.new_messages);
                                                    format!("{n} new message{} since", if n == 1 { "" } else { "s" })
                                                })
                                                .named("thread-summary-stale")
                                                .text_size(12.0)
                                                .text_color(move || c.get().status.amber.fg),
                                            )
                                            .child(
                                                button(ButtonVariant::Outline, ButtonSize::Xs)
                                                    .named("thread-summary-update")
                                                    .child("Update")
                                                    .on_click(move |_| call(regen.as_ref(), ())),
                                            )
                                    }
                                },
                            ))
                    }
                },
            );
            div()
                .named("thread-summary")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| p.title.clone())))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .overflow(Overflow::Hidden)
                .child(header)
                .child(body)
                .child(footer)
        })
        .into_element()
    }
}

/// One list of the card under its heading (the summary has none), drawn only when it has rows to show.
fn section(
    c: ChatcnHandle,
    data: Computed<ThreadSummaryProps>,
    expanded: Computed<bool>,
    s: Section,
    jump: Option<Callback<String>>,
) -> gui::component::Show {
    let rows = Computed::new(move || data.with(|p| rows_of(p, s, expanded.get())));
    let count = move || {
        data.with(|p| match s {
            Section::Summary => p.summary.len(),
            Section::Decisions => p.decisions.len(),
            Section::Questions => p.questions.len(),
            Section::Files => p.files.len(),
        })
    };
    show(
        move || rows.with(|r| !r.is_empty()),
        move || {
            let jump = jump.clone();
            div()
                .named("thread-summary-section")
                .role(Role::Group)
                .aria_label(s.title().to_owned())
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .when(s != Section::Summary, |d| {
                    d.child(
                        div()
                            .display(Display::Flex)
                            .gap(6.0)
                            .padding_bottom(4.0)
                            .text_size(12.0)
                            .font_weight(500)
                            .text_color(move || c.get().fg_muted)
                            .child(div().role(Role::Heading).aria_level(3).child(gui::text(s.title())))
                            .child(text_bound(move || count().to_string()).text_color(move || c.get().fg_subtle)),
                    )
                })
                .child(each(
                    move || rows.get(),
                    |(i, _)| *i,
                    move |row| {
                        let item = Computed::new(move || row.with_item(|(_, it)| it.clone()));
                        point_row(c, item, jump.clone())
                    },
                ))
        },
    )
}

/// A point or a file, with its Jump to link.
fn point_row(c: ChatcnHandle, item: Computed<Item>, jump: Option<Callback<String>>) -> Div {
    let i = Interaction::new();
    let link = Interaction::new();
    let target = move || match item.get() {
        Item::Point(_, p, _) => p.message_id,
        Item::File(f) => f.message_id,
    };
    let text = move || match item.get() {
        Item::Point(_, p, _) => p.text,
        Item::File(f) => f.path,
    };
    // The newest point while streaming carries the caret; the row's item says so, so it follows the row.
    let newest = move || item.with(|it| matches!(it, Item::Point(_, _, true)));
    let can_jump = jump.is_some();
    div()
        .named("thread-summary-point")
        .interaction(i)
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(10.0)
        .min_height(26.0)
        .padding_y(3.0)
        .text_size(14.0)
        .line_height(LineHeight::Px(20.0))
        .child(gui::component::dynamic_view(
            move || match item.get() {
                Item::Point(s, _, _) => (Some(s), None),
                Item::File(f) => (None, f.status),
            },
            move |k| match k {
                (Some(Section::Decisions), _) => div()
                    .aria_hidden(true)
                    .padding_top(3.0)
                    .icon_size(14.0)
                    .text_color(move || c.get().fg_subtle)
                    .child(icon(Icon::Check)),
                (Some(Section::Questions), _) => div()
                    .padding_top(3.0)
                    .icon_size(14.0)
                    .aria_label("Open question".to_owned())
                    .text_color(move || c.get().status.amber.fg)
                    .child(icon(Icon::CircleHelp)),
                (Some(_), _) => div()
                    .aria_hidden(true)
                    .width(14.0)
                    .height(20.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .child(div().size(4.0).radius(2.0).background(move || c.get().fg_subtle)),
                (None, Some(ch)) => div().padding_top(2.0).child(change_tile(c, *ch)),
                (None, None) => div().width(16.0),
            },
        ))
        .child(gui::component::dynamic_view(
            move || matches!(item.get(), Item::File(_)),
            move |file| {
                if *file {
                    div()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(gui::component::dynamic_view(text, move |p| path_view(c, p)))
                        .into_element()
                } else {
                    div()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(text_bound(text).named("thread-summary-text"))
                        .into_element()
                }
            },
        ))
        .child(show(newest, move || {
            div()
                .named("thread-summary-caret")
                .aria_hidden(true)
                .width(2.0)
                .height(16.0)
                .margin_top(2.0)
                .background(move || c.get().fg_muted)
                .animation(crate::motion::blink())
        }))
        .child(show(
            move || can_jump && target().is_some(),
            move || {
                let jump = jump.clone();
                let go = move || {
                    if let Some(id) = target() {
                        call(jump.as_ref(), id);
                    }
                };
                let go_key = go.clone();
                div()
                    .named("thread-summary-jump")
                    .interaction(link)
                    .role(Role::Link)
                    .focusable()
                    .aria_label(move || Some(format!("Jump to: {}", text())))
                    .flex_shrink(0.0)
                    .hit_slop(10.0)
                    .padding_x(4.0)
                    .radius(move || c.get().radius.xs)
                    .text_size(12.0)
                    .cursor(Cursor::Pointer)
                    .underline(move || link.hovered())
                    .text_color(move || c.get().fg_subtle)
                    // Shown on hover of the row and on focus, at once; always reachable by Tab.
                    .opacity(move || {
                        if i.hovered() || link.focus_visible() || link.focused() {
                            1.0
                        } else {
                            0.0
                        }
                    })
                    .ring(move || link.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| go())
                    .on_key_down(move |ev| {
                        if ev.is(gui::NamedKey::Enter) || ev.is(gui::NamedKey::Space) {
                            go_key();
                            true
                        } else {
                            false
                        }
                    })
                    .child(gui::text("Jump to"))
            },
        ))
}
