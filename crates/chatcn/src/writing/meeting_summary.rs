//! What a meeting settled: decisions, action items with owners and dates, and open questions, each linked to its
//! moment, with a meeting strip that marks where every item was said.
//!
//! Each kind has its own shape on the strip and in the list (a diamond for decisions, a dot for actions, a ring for
//! open questions), so the strip reads at a glance and survives grayscale. Pointing at an item lights its mark and
//! dims the rest over 150 ms; `active_id` does the same from outside. Overdue actions say so in words as well as red.
//! Tab moves through checks and timestamps; Space on a check marks the action done, Enter on a timestamp plays from
//! there. Without `on_action_done_change` the checks are read only. A partial summary stays visible while loading,
//! streaming or after an error.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use super::parts::{Latest, col, glyph, row};
use crate::evals::scores_parts::OnePress;
use crate::computer_use::clock_text;
use crate::conversation::{CaretStatus, StreamingCaretProps, streaming_caret};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A decision the meeting made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct MeetingDecision {
    /// Unique id.
    pub id: String,
    /// What was decided.
    pub text: String,
    /// When it was said, in ms from the start: adds a mark and a jump.
    pub at: Option<u64>,
}

impl MeetingDecision {
    /// Decision `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            at: None,
        }
    }

    setters!(at: Option<u64>);
}

/// An action item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct MeetingAction {
    /// Unique id.
    pub id: String,
    /// What is to be done.
    pub text: String,
    /// When it was said, in ms.
    pub at: Option<u64>,
    /// Who does it.
    pub owner: Option<String>,
    /// When it is due, as words (`Fri 6 Nov`).
    pub due: Option<String>,
    /// Done.
    pub done: bool,
    /// Past its date.
    pub overdue: bool,
}

impl MeetingAction {
    /// Action `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            ..Self::default()
        }
    }

    setters!(at: Option<u64>, owner: Option<String>, due: Option<String>, done: bool, overdue: bool);
}

/// A question still open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct MeetingQuestion {
    /// Unique id.
    pub id: String,
    /// The question.
    pub text: String,
    /// When it was raised, in ms.
    pub at: Option<u64>,
    /// Who raised it.
    pub raised_by: Option<String>,
}

impl MeetingQuestion {
    /// Question `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            ..Self::default()
        }
    }

    setters!(at: Option<u64>, raised_by: Option<String>);
}

/// Where a summary is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeetingStatus {
    /// Done.
    #[default]
    Idle,
    /// Nothing yet.
    Loading,
    /// Items are arriving.
    Streaming,
    /// It stopped; what arrived stays.
    Error,
}

/// What a meeting summary shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct MeetingSummaryProps {
    /// The heading.
    pub title: String,
    /// The line under it.
    pub meta: Option<String>,
    /// The strip's length in ms; the last moment when not given.
    pub duration_ms: Option<u64>,
    /// Decisions.
    pub decisions: Vec<MeetingDecision>,
    /// Action items.
    pub actions: Vec<MeetingAction>,
    /// Open questions.
    pub questions: Vec<MeetingQuestion>,
    /// The item lit from outside (a player).
    pub active_id: Option<String>,
    /// Where it is.
    pub status: MeetingStatus,
    /// What went wrong.
    pub error: Option<String>,
    /// Jump buttons: `f(ms, id)`. Without it the times are plain text.
    pub on_seek: Option<Callback<(u64, String)>>,
    /// Checks: `f(id, done)`. Without it they are read only.
    pub on_action_done_change: Option<Callback<(String, bool)>>,
    /// Retry after an error.
    pub on_retry: Option<Callback<()>>,
}

impl MeetingSummaryProps {
    /// A summary titled `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    setters!(
        title: String,
        meta: Option<String>,
        duration_ms: Option<u64>,
        decisions: Vec<MeetingDecision>,
        actions: Vec<MeetingAction>,
        questions: Vec<MeetingQuestion>,
        active_id: Option<String>,
        status: MeetingStatus,
        error: Option<String>,
    );

    /// Jump buttons: `f(ms, id)`.
    #[must_use]
    pub fn on_seek(mut self, f: impl Fn(u64, String) + 'static) -> Self {
        self.on_seek = Some(Callback::new(move |(ms, id)| f(ms, id)));
        self
    }

    /// Checks: `f(id, done)`.
    #[must_use]
    pub fn on_action_done_change(mut self, f: impl Fn(String, bool) + 'static) -> Self {
        self.on_action_done_change = Some(Callback::new(move |(id, done)| f(id, done)));
        self
    }

    /// Retry: `f()`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Every item, in strip order: kind, id, text, moment.
    fn marks(&self) -> Vec<Mark> {
        let d = self.decisions.iter().map(|x| (Kind::Decision, &x.id, &x.text, x.at));
        let a = self.actions.iter().map(|x| (Kind::Action, &x.id, &x.text, x.at));
        let q = self.questions.iter().map(|x| (Kind::Question, &x.id, &x.text, x.at));
        d.chain(a)
            .chain(q)
            .filter_map(|(kind, id, text, at)| {
                Some(Mark {
                    kind,
                    id: id.clone(),
                    text: text.clone(),
                    at: at?,
                })
            })
            .collect()
    }

    /// The strip's length: the given one, or the last moment.
    #[must_use]
    pub fn length(&self) -> u64 {
        self.duration_ms
            .unwrap_or_else(|| self.marks().iter().map(|m| m.at).max().unwrap_or(0))
    }

    /// The newest item's id (the last one of the last non-empty kind), where the streaming caret sits.
    fn newest(&self) -> Option<String> {
        self.questions
            .last()
            .map(|x| x.id.clone())
            .or_else(|| self.actions.last().map(|x| x.id.clone()))
            .or_else(|| self.decisions.last().map(|x| x.id.clone()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Decision,
    Action,
    Question,
}

impl Kind {
    const fn word(self) -> &'static str {
        match self {
            Self::Decision => "Decision",
            Self::Action => "Action",
            Self::Question => "Open question",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Mark {
    kind: Kind,
    id: String,
    text: String,
    at: u64,
}

/// A kind's shape, `side` px: diamond, dot or ring.
fn shape(c: ChatcnHandle, kind: Kind, side: impl Fn() -> f32 + Copy + 'static) -> gui::Div {
    let d = div().aria_hidden(true).flex_shrink(0.0).size(side);
    match kind {
        Kind::Decision => d.rotate(45.0).radius(1.0).background(move || c.get().fg),
        Kind::Action => d.radius(move || side() / 2.0).background(move || c.get().fg),
        Kind::Question => d
            .radius(move || side() / 2.0)
            .border(1.5)
            .border_color(move || c.get().fg)
            .background(move || c.get().bg),
    }
}

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<MeetingSummaryProps>,
    latest: Latest<MeetingSummaryProps>,
    /// The item pointed at here.
    hovered: Signal<Option<String>>,
    /// The lit item: pointed at here, or the one given from outside.
    lit: Computed<Option<String>>,
}

impl Cx {
    fn seek(self, at: u64, id: String) {
        if let Some(f) = self.latest.now(|p| p.on_seek.clone()) {
            f.call((at, id));
        }
    }
}

/// The jump button for an item at `at` (tracked).
fn jump(cx: Cx, id: impl Fn() -> String + Copy + 'static, at: impl Fn() -> Option<u64> + Copy + 'static) -> Element {
    let c = cx.c;
    show(
        move || at().is_some(),
        move || {
            let seeks = move || cx.data.with(|p| p.on_seek.is_some());
            let i = Interaction::new();
            row(4.0)
                .named("meeting-summary-jump")
                .interaction(i)
                .role(move || if seeks() { Role::Button } else { Role::GenericContainer })
                .focusable()
                .tab_stop(seeks)
                .aria_label(move || Some(format!("Play from {}", clock_text(at().unwrap_or(0)))))
                .flex_shrink(0.0)
                .padding_x(6.0)
                .height(22.0)
                .radius(move || c.get().radius.sm)
                .hit_slop(8.0)
                .cursor(move || if seeks() { Cursor::Pointer } else { Cursor::Default })
                .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    if let Some(ms) = at() {
                        cx.seek(ms, id());
                    }
                })
                .child(show(seeks, || glyph(crate::composer::glyphs::play(), 9.0)))
                .child(
                    text_bound(move || clock_text(at().unwrap_or(0)))
                        .aria_hidden(true)
                        .font_family(move || c.mono())
                        .text_size(11.0)
                        .tabular_nums(true),
                )
        },
    )
    .into_element()
}

/// An item row: its leading part, its words and the line under them, its jump.
fn item_row(
    cx: Cx,
    id: impl Fn() -> String + Copy + 'static,
    lead: Element,
    words: impl Fn() -> String + 'static,
    under: Element,
    at: impl Fn() -> Option<u64> + Copy + 'static,
    done: impl Fn() -> bool + Copy + 'static,
) -> gui::Div {
    let c = cx.c;
    let i = Interaction::new();
    let mine = move || cx.lit.with(|l| l.as_deref() == Some(id().as_str()));
    let dim = move || cx.lit.with(Option::is_some) && !mine();
    let _hover = gui::watch(
        move || i.hovered(),
        move |h, _| {
            if *h {
                cx.hovered.set(Some(id()));
            } else if cx.hovered.get_untracked().as_deref() == Some(id().as_str()) {
                cx.hovered.set(None);
            }
        },
    );
    gui::on_cleanup(move || {
        if cx.hovered.is_alive() && cx.hovered.get_untracked().as_deref() == Some(id().as_str()) {
            cx.hovered.set(None);
        }
    });
    let newest = move || {
        cx.data
            .with(|p| p.status == MeetingStatus::Streaming && p.newest().as_deref() == Some(id().as_str()))
    };
    row(12.0)
        .named("meeting-summary-item")
        .role(Role::ListItem)
        .interaction(i)
        .align_items(Align::Start)
        .padding_x(8.0)
        .padding_y(6.0)
        .margin_x(-8.0)
        .radius(move || c.get().radius.md)
        .background(move || mine().then(|| c.get().fill))
        .transition(Properties::BACKGROUND)
        .duration_ms(150.0)
        .child(div().margin_top(4.0).child(lead))
        .child(
            col(4.0)
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_width(0.0)
                .child(
                    row(0.0)
                        .align_items(Align::End)
                        .flex_wrap(true)
                        .child(
                            text_bound(words)
                                .named("meeting-summary-text")
                                .flex_shrink(1.0)
                                .min_width(0.0)
                                .text_size(14.0)
                                .line_height(LineHeight::Px(23.0))
                                .line_through(done)
                                .text_color(move || if done() || dim() { c.get().fg_subtle } else { c.get().fg })
                                .transition(Properties::COLOR)
                                .duration_ms(150.0),
                        )
                        .child(show(newest, || {
                            streaming_caret(
                                StreamingCaretProps::default()
                                    .text_size(14.0)
                                    .status(CaretStatus::Streaming),
                            )
                        })),
                )
                .child(under),
        )
        .child(jump(cx, id, at))
}

/// A section: its heading with its count, then its rows.
fn section(
    cx: Cx,
    name: &'static str,
    title: &'static str,
    count: impl Fn() -> usize + Copy + 'static,
    list: Element,
) -> gui::Div {
    let c = cx.c;
    col(6.0)
        .named(name)
        .role(Role::Region)
        .aria_label(move || Some(format!("{title}, {}", count())))
        .child(
            row(8.0)
                .margin_bottom(4.0)
                .child(text(title).text_size(13.0).font_weight(600))
                .child(
                    text_bound(move || count().to_string())
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(col(2.0).role(Role::List).child(list))
}

/// The strip: a line from 0:00 to the end, one mark per item with a moment.
fn strip(cx: Cx) -> gui::Div {
    let Cx { c, data, lit, .. } = cx;
    col(8.0)
        .named("meeting-summary-strip")
        .child(
            div()
                .position(Position::Relative)
                .height(16.0)
                .child(
                    div()
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .left(0.0)
                        .right(0.0)
                        .top(8.0)
                        .height(1.0)
                        .background(move || c.get().border),
                )
                .child(each(
                    move || data.with(MeetingSummaryProps::marks),
                    |m: &Mark| m.id.clone(),
                    move |row| {
                        let kind = row.item_untracked().kind;
                        let mine = move || lit.with(|l| l.as_deref() == Some(row.key().as_str()));
                        let dim = move || lit.with(Option::is_some) && !mine();
                        let side = move || if mine() { 12.0 } else { 8.0 };
                        let place = move || {
                            let len = data.with(MeetingSummaryProps::length).max(1);
                            let at = row.with_item(|m| m.at).min(len);
                            // Hundredths of a percent, in integers, then a percent of the strip.
                            let bp = at.saturating_mul(10_000).checked_div(len).unwrap_or(0);
                            f32::from(u16::try_from(bp).unwrap_or(10_000)) / 100.0
                        };
                        div()
                            .named("meeting-summary-mark")
                            .role(Role::Image)
                            .aria_label(move || {
                                Some(
                                    row.with_item(|m| format!("{} at {}: {}", m.kind.word(), clock_text(m.at), m.text)),
                                )
                            })
                            .position(Position::Absolute)
                            .left(move || pct(place()))
                            .top(0.0)
                            .width(16.0)
                            .height(16.0)
                            .margin_left(-8.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .opacity(move || if dim() { 0.35 } else { 1.0 })
                            .transition(Properties::OPACITY)
                            .duration_ms(150.0)
                            .cursor(Cursor::Pointer)
                            .on_click(move |_| {
                                let m = row.item_untracked();
                                cx.seek(m.at, m.id);
                            })
                            .child(shape(c, kind, side))
                    },
                )),
        )
        .child(
            row(0.0)
                .aria_hidden(true)
                .justify_content(Justify::Between)
                .font_family(move || c.mono())
                .text_size(11.0)
                .text_color(move || c.get().fg_subtle)
                .child(text("0:00"))
                .child(text_bound(move || clock_text(data.with(MeetingSummaryProps::length)))),
        )
}

/// A meeting summary being built; see [`meeting_summary`].
#[must_use]
pub struct MeetingSummary {
    props: Value<MeetingSummaryProps>,
}

/// What a meeting settled (`props` a value or a closure).
pub fn meeting_summary<M>(props: impl IntoValue<MeetingSummaryProps, M>) -> MeetingSummary {
    MeetingSummary {
        props: props.into_value(),
    }
}

impl IntoElement for MeetingSummary {
    fn into_element(self) -> Element {
        let Self { props } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let hovered = Signal::new(None::<String>);
            let lit = Computed::new(move || hovered.get().or_else(|| data.with(|p| p.active_id.clone())));
            let cx = Cx {
                c,
                data,
                latest,
                hovered,
                lit,
            };
            // Retry is answered by the app: held only while its callback runs.
            let retry = OnePress::new(|| ());
            let lead = move |kind: Kind| {
                div()
                    .size(14.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .child(shape(c, kind, || 8.0))
                    .into_element()
            };
            let decisions = move || {
                each(
                    move || data.with(|p| p.decisions.clone()),
                    |d: &MeetingDecision| d.id.clone(),
                    move |r| {
                        item_row(
                            cx,
                            move || r.key(),
                            lead(Kind::Decision),
                            move || r.with_item(|d| d.text.clone()),
                            div().into_element(),
                            move || r.with_item(|d| d.at),
                            || false,
                        )
                    },
                )
            };
            let actions = move || {
                each(
                    move || data.with(|p| p.actions.clone()),
                    |a: &MeetingAction| a.id.clone(),
                    move |r| {
                        let done = move || r.with_item(|a| a.done);
                        let check = shadcn::checkbox()
                            .checked(move || shadcn::CheckedState::from(done()))
                            .disabled(move || data.with(|p| p.on_action_done_change.is_none()))
                            .on_change(move |on: bool| {
                                let id = r.key();
                                if let Some(f) = latest.now(|p| p.on_action_done_change.clone()) {
                                    f.call((id, on));
                                }
                            })
                            .class(move |d| {
                                d.named("meeting-summary-check")
                                    .aria_label(move || Some(r.with_item(|a| a.text.clone())))
                            })
                            .into_element();
                        item_row(
                            cx,
                            move || r.key(),
                            check,
                            move || r.with_item(|a| a.text.clone()),
                            show(
                                move || r.with_item(|a| a.owner.is_some() || a.due.is_some()),
                                move || {
                                    row(6.0)
                                        .text_size(12.0)
                                        .child(show(
                                            move || r.with_item(|a| a.owner.is_some()),
                                            move || {
                                                text_bound(move || r.with_item(|a| a.owner.clone().unwrap_or_default()))
                                                    .font_weight(500)
                                                    .text_color(move || c.get().fg_muted)
                                            },
                                        ))
                                        .child(show(
                                            move || r.with_item(|a| a.owner.is_some() && a.due.is_some()),
                                            move || text("·").text_color(move || c.get().fg_faint),
                                        ))
                                        .child(show(
                                            move || r.with_item(|a| a.due.is_some()),
                                            move || {
                                                text_bound(move || {
                                                    r.with_item(|a| {
                                                        let due = a.due.clone().unwrap_or_default();
                                                        if a.overdue && !a.done {
                                                            format!("Overdue, {due}")
                                                        } else {
                                                            format!("Due {due}")
                                                        }
                                                    })
                                                })
                                                .named("meeting-summary-due")
                                                .text_color(
                                                    move || {
                                                        if r.with_item(|a| a.overdue && !a.done) {
                                                            c.get().status.red.fg
                                                        } else {
                                                            c.get().fg_subtle
                                                        }
                                                    },
                                                )
                                            },
                                        ))
                                },
                            )
                            .into_element(),
                            move || r.with_item(|a| a.at),
                            done,
                        )
                    },
                )
            };
            let questions = move || {
                each(
                    move || data.with(|p| p.questions.clone()),
                    |q: &MeetingQuestion| q.id.clone(),
                    move |r| {
                        item_row(
                            cx,
                            move || r.key(),
                            lead(Kind::Question),
                            move || r.with_item(|q| q.text.clone()),
                            show(
                                move || r.with_item(|q| q.raised_by.is_some()),
                                move || {
                                    text_bound(move || {
                                        r.with_item(|q| {
                                            format!("Raised by {}", q.raised_by.clone().unwrap_or_default())
                                        })
                                    })
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle)
                                },
                            )
                            .into_element(),
                            move || r.with_item(|q| q.at),
                            || false,
                        )
                    },
                )
            };
            let nothing =
                move || data.with(|p| p.decisions.is_empty() && p.actions.is_empty() && p.questions.is_empty());
            col(24.0)
                .named("meeting-summary")
                .role(Role::Article)
                .aria_label(move || Some(data.with(|p| p.title.clone())))
                .text_color(move || c.get().fg)
                .child(
                    col(6.0)
                        .child(
                            text_bound(move || data.with(|p| p.title.clone()))
                                .role(Role::Heading)
                                .text_size(18.0)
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
                .child(show(move || data.with(|p| !p.marks().is_empty()), move || strip(cx)))
                .child(show(
                    move || data.with(|p| p.status == MeetingStatus::Error),
                    move || {
                        row(10.0)
                            .named("meeting-summary-error")
                            .role(Role::Alert)
                            .align_items(Align::Start)
                            .padding(12.0)
                            .radius(move || c.get().radius.lg)
                            .border(1.0)
                            .border_color(move || c.get().status.red.border)
                            .background(move || c.get().status.red.bg)
                            .child(
                                glyph(gui::Icon::CircleAlert, 14.0)
                                    .margin_top(3.0)
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        p.error.clone().unwrap_or_else(|| "The summary stopped partway.".into())
                                    })
                                })
                                .flex_grow(1.0)
                                .flex_shrink(1.0)
                                .min_width(0.0)
                                .text_size(13.0),
                            )
                            .child(show(
                                move || data.with(|p| p.on_retry.is_some()),
                                move || {
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .child(text("Retry"))
                                        .into_div()
                                        .named("meeting-summary-retry")
                                        .on_click(move |_| {
                                            retry.run(|| {
                                                if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                                    f.call(());
                                                }
                                            });
                                        })
                                },
                            ))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.status == MeetingStatus::Loading) && nothing(),
                    move || {
                        col(10.0)
                            .named("meeting-summary-loading")
                            .child(
                                text("Summarising the meeting")
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_muted)
                                    .shimmer(crate::motion::shimmer()),
                            )
                            .children([90.0, 75.0, 82.0].map(|w| {
                                div()
                                    .aria_hidden(true)
                                    .width(pct(w))
                                    .height(10.0)
                                    .radius(5.0)
                                    .background(move || c.get().fill)
                            }))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.status == MeetingStatus::Idle) && nothing(),
                    move || {
                        text("Nothing was decided, assigned or left open.")
                            .named("meeting-summary-empty")
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.decisions.is_empty()),
                    move || {
                        section(
                            cx,
                            "meeting-summary-decisions",
                            "Decisions",
                            move || data.with(|p| p.decisions.len()),
                            decisions().into_element(),
                        )
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.actions.is_empty()),
                    move || {
                        section(
                            cx,
                            "meeting-summary-actions",
                            "Action items",
                            move || data.with(|p| p.actions.len()),
                            actions().into_element(),
                        )
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.questions.is_empty()),
                    move || {
                        section(
                            cx,
                            "meeting-summary-questions",
                            "Open questions",
                            move || data.with(|p| p.questions.len()),
                            questions().into_element(),
                        )
                    },
                ))
        })
        .into_element()
    }
}
