//! Run inbox: background runs in one list, in the order given, with filters (All, Needs input with a count,
//! Running, Done) and static unread dots. Arrow keys, Home and End move through the rows; Enter opens one. Mark
//! all read shows while anything is unread. While loading it shows skeleton rows; with nothing to list, an empty
//! state.
//!
//! The filters are toggle buttons (`aria-pressed`); an unread row adds "unread" to its name; the open run has
//! `aria-current`. Filter changes and moves by key are instant; a row's hover fill changes over 150 ms. Rows keep
//! one tab stop (the open run, else the first), so Tab enters the list once.

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    AriaCurrent, Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Model, NamedKey, Role, Signal, Toggled,
    div, icon, text, text_bound,
};

use crate::motion;
use crate::runs::background_run::{elapsed, status_glyph, unread_dot};
use crate::runs::glyphs;
use crate::runs::parts::{Tone, act};
use crate::runs::{BackgroundRunData, BackgroundRunStatus};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Which runs show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RunFilter {
    /// Every run.
    #[default]
    All,
    /// Runs waiting for you.
    NeedsInput,
    /// Runs queued or working.
    Running,
    /// Runs that ended: done, failed or cancelled.
    Done,
}

impl RunFilter {
    /// Every filter, in order.
    pub const ALL: [Self; 4] = [Self::All, Self::NeedsInput, Self::Running, Self::Done];

    /// Its word.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::NeedsInput => "Needs input",
            Self::Running => "Running",
            Self::Done => "Done",
        }
    }

    /// Whether `status` shows under it.
    #[must_use]
    pub const fn admits(self, status: BackgroundRunStatus) -> bool {
        use BackgroundRunStatus as S;
        match self {
            Self::All => true,
            Self::NeedsInput => matches!(status, S::NeedsInput),
            Self::Running => matches!(status, S::Queued | S::Running),
            Self::Done => matches!(status, S::Done | S::Failed | S::Cancelled),
        }
    }
}

/// What a run inbox lists.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RunInboxProps {
    /// The runs, in the order they show.
    pub runs: Vec<BackgroundRunData>,
    /// The open run: highlighted, `aria-current`.
    pub selected_id: Option<String>,
    /// Skeleton rows in place of the list.
    pub loading: bool,
    /// The heading: Runs.
    pub title: String,
}

impl Default for RunInboxProps {
    fn default() -> Self {
        Self {
            runs: Vec::new(),
            selected_id: None,
            loading: false,
            title: "Runs".to_owned(),
        }
    }
}

impl RunInboxProps {
    setters!(
        runs: Vec<BackgroundRunData>,
        selected_id: Option<String>,
        loading: bool,
        title: String,
    );

    /// An inbox of `runs`.
    #[must_use]
    pub fn new(runs: Vec<BackgroundRunData>) -> Self {
        Self {
            runs,
            ..Self::default()
        }
    }
}

/// A run inbox being built.
#[must_use]
pub struct RunInbox {
    props: gui::value::Value<RunInboxProps>,
    filter: Bind<RunFilter>,
    on_open: Option<Callback<BackgroundRunData>>,
    on_mark_all_read: Option<Callback<()>>,
}

/// A run inbox showing `props` (a value, or a closure that reads the runs); its filter is its own until bound.
pub fn run_inbox<M>(props: impl IntoValue<RunInboxProps, M>) -> RunInbox {
    RunInbox {
        props: props.into_value(),
        filter: Bind::default_value(RunFilter::All),
        on_open: None,
        on_mark_all_read: None,
    }
}

impl RunInbox {
    /// The filter is the caller's, both ways.
    pub fn filter(mut self, model: impl Into<Model<RunFilter>>) -> Self {
        self.filter = self.filter.with_model(model);
        self
    }

    /// The filter at first, kept by the inbox.
    pub fn default_filter(mut self, filter: RunFilter) -> Self {
        self.filter = self.filter.with_default(filter);
        self
    }

    /// Hears every change of filter.
    pub fn on_filter_change(mut self, f: impl Into<Callback<RunFilter>>) -> Self {
        self.filter = self.filter.on_change(f);
        self
    }

    /// Hears a run opened (a click or Enter). Mark it read here.
    pub fn on_open(mut self, f: impl Fn(BackgroundRunData) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }

    /// Shows Mark all read while anything is unread.
    pub fn on_mark_all_read(mut self, f: impl Fn() + 'static) -> Self {
        self.on_mark_all_read = Some(Callback::new(move |()| f()));
        self
    }
}

/// The inbox's state behind its rows. `Copy`.
#[derive(Clone, Copy)]
struct Inbox {
    data: Computed<RunInboxProps>,
    shown: Computed<Vec<BackgroundRunData>>,
    /// The row that holds the tab stop.
    active: Signal<Option<String>>,
    /// A row to focus: it focuses itself.
    want: Signal<Option<String>>,
    open: Signal<Option<Callback<BackgroundRunData>>>,
}

impl Inbox {
    fn ids(self) -> Vec<String> {
        self.shown.with_untracked(|v| v.iter().map(|r| r.id.clone()).collect())
    }

    /// Move the focus from `id` by key: the next, the previous, the first or the last row.
    fn step(self, id: &str, key: NamedKey) -> bool {
        let ids = self.ids();
        let Some(at) = ids.iter().position(|i| i == id) else {
            return false;
        };
        let to = match key {
            NamedKey::ArrowDown => at.saturating_add(1).min(ids.len().saturating_sub(1)),
            NamedKey::ArrowUp => at.saturating_sub(1),
            NamedKey::Home => 0,
            NamedKey::End => ids.len().saturating_sub(1),
            _ => return false,
        };
        if let Some(next) = ids.get(to) {
            self.active.set(Some(next.clone()));
            self.want.set(Some(next.clone()));
        }
        true
    }

    fn open(self, id: &str) {
        self.active.set(Some(id.to_owned()));
        let run = self.shown.with_untracked(|v| v.iter().find(|r| r.id == id).cloned());
        if let (Some(run), Some(f)) = (run, self.open.get_untracked()) {
            let _ = f.call(run);
        }
    }

    /// The row holding the tab stop: the active one if listed, else the open run, else the first.
    fn tab_stop(self) -> Option<String> {
        let ids = self.shown.with(|v| v.iter().map(|r| r.id.clone()).collect::<Vec<_>>());
        let pick = |c: Option<String>| c.filter(|c| ids.contains(c));
        pick(self.active.get())
            .or_else(|| pick(self.data.with(|p| p.selected_id.clone())))
            .or_else(|| ids.first().cloned())
    }
}

impl IntoElement for RunInbox {
    fn into_element(self) -> Element {
        let Self {
            props,
            filter,
            on_open,
            on_mark_all_read,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let filter = once::use_model(filter);
            let data = Computed::new(move || crate::read(&props));
            let shown = Computed::new(move || {
                let f = filter.get().unwrap_or_default();
                data.with(|p| {
                    p.runs
                        .iter()
                        .filter(|r| f.admits(r.status))
                        .cloned()
                        .collect::<Vec<_>>()
                })
            });
            let inbox = Inbox {
                data,
                shown,
                active: Signal::new(None),
                want: Signal::new(None),
                open: Signal::new(on_open),
            };
            let unread = Computed::new(move || data.with(|p| p.runs.iter().filter(|r| r.unread).count()));
            let mark = on_mark_all_read.clone();
            div()
                .named("run-inbox")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .text_color(move || c.get().fg)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .height(28.0)
                        .padding_x(8.0)
                        .child(
                            text_bound(move || data.with(|p| p.title.clone()))
                                .named("run-inbox-title")
                                .role(Role::Heading)
                                .text_size(14.0)
                                .font_weight(500),
                        )
                        .child(show(
                            move || unread.get() > 0,
                            move || {
                                text_bound(move || format!("{} unread", unread.get()))
                                    .named("run-inbox-unread")
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        ))
                        .child(div().flex_grow(1.0))
                        .child(show(
                            move || unread.get() > 0 && on_mark_all_read.is_some(),
                            move || {
                                let mark = mark.clone();
                                act(c, "run-inbox-mark-all-read", Tone::Quiet, || false)
                                    .height(24.0)
                                    .padding_x(6.0)
                                    .text_size(12.0)
                                    .child(icon(glyphs::check_check()))
                                    .child(text("Mark all read"))
                                    .on_click(move |_| {
                                        if let Some(f) = &mark {
                                            let _ = f.call(());
                                        }
                                    })
                            },
                        )),
                )
                .child(filters(c, data, filter))
                .child(
                    show(move || data.with(|p| p.loading), move || skeleton(c)).or_else(move || {
                        div()
                            // Read `data`, not the deduped `shown`: the empty state reads `data`, and a show whose
                            // condition is a computed that recomputes to the same value drops its children's
                            // updates (gui issue filed by CHATCN-B06).
                            .child(show(
                                move || {
                                    let f = filter.get().unwrap_or_default();
                                    data.with(|p| !p.runs.iter().any(|r| f.admits(r.status)))
                                },
                                move || empty(c, data),
                            ))
                            .child(
                                div()
                                    .named("run-inbox-list")
                                    .role(Role::List)
                                    .aria_label(move || Some(data.with(|p| p.title.clone())))
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .gap(2.0)
                                    .child(each(
                                        move || shown.get().into_iter().map(Listed).collect::<Vec<_>>(),
                                        |r: &Listed| r.0.id.clone(),
                                        move |row| once::component(move || run_row(c, inbox, row)).into_element(),
                                    )),
                            )
                    }),
                )
        })
        .into_element()
    }
}

/// The segmented filter: four toggle buttons, Needs input with its count in a filled circle.
fn filters(c: ChatcnHandle, data: Computed<RunInboxProps>, filter: once::UseModel<RunFilter>) -> Div {
    let count = move |f: RunFilter| data.with(|p| p.runs.iter().filter(|r| f.admits(r.status)).count());
    RunFilter::ALL.into_iter().fold(
        div()
            .named("run-inbox-filters")
            .role(Role::Group)
            .aria_label("Filter runs")
            .display(Display::Flex)
            .gap(2.0)
            .padding(2.0)
            .radius(move || c.get().radius.md)
            .background(move || c.get().fill),
        move |row, f| {
            let i = Interaction::new();
            let on = move || filter.get() == Some(f);
            row.child(
                div()
                    .named("run-inbox-filter")
                    .interaction(i)
                    .focusable()
                    .role(Role::Button)
                    .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
                    .aria_label(move || {
                        Some(match f {
                            RunFilter::All => f.label().to_owned(),
                            _ => format!("{}, {}", f.label(), count(f)),
                        })
                    })
                    .flex_grow(1.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .gap(6.0)
                    .height(28.0)
                    .padding_x(10.0)
                    .radius(move || c.get().radius.sm)
                    .text_size(13.0)
                    .font_weight(move || if on() { 500 } else { 400 })
                    .nowrap(true)
                    .cursor(Cursor::Pointer)
                    .text_color(move || {
                        if on() || i.hovered() {
                            c.get().fg
                        } else {
                            c.get().fg_muted
                        }
                    })
                    .background(move || on().then(|| c.get().bg))
                    .border(1.0)
                    .border_color(move || if on() { c.get().border } else { gui::Color::TRANSPARENT })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| filter.set(f))
                    .child(text(f.label()))
                    .child(show(
                        move || f != RunFilter::All && count(f) > 0,
                        move || {
                            let loud = f == RunFilter::NeedsInput;
                            text_bound(move || count(f).to_string())
                                .named("run-inbox-count")
                                .aria_hidden(true)
                                .text_size(11.0)
                                .font_weight(if loud { 600 } else { 400 })
                                .tabular_nums(true)
                                .min_width(16.0)
                                .height(16.0)
                                .padding_x(4.0)
                                .radius(999.0)
                                .text_align(TextAlign::Center)
                                .text_color(move || if loud { c.get().bg } else { c.get().fg_subtle })
                                .background(move || loud.then(|| c.get().fg))
                        },
                    )),
            )
        },
    )
}

/// A run as a row holds it: compared as its data is (a progress that is not a number never equals itself, which
/// only redraws the row).
#[derive(Clone, Debug, PartialEq)]
struct Listed(BackgroundRunData);

impl Eq for Listed {}

/// One run: unread dot, glyph, title, the status word or the time; the line; the context.
fn run_row(c: ChatcnHandle, inbox: Inbox, row: Row<Listed, String>) -> Div {
    let id = row.key();
    let run = Computed::new(move || row.with_item(|r| r.0.clone()));
    let status = Computed::new(move || run.with(|r| r.status));
    let key = Signal::new(id.clone());
    let selected = move || key.with_untracked(|k| inbox.data.with(|p| p.selected_id.as_deref() == Some(k.as_str())));
    let stop = move || key.with_untracked(|k| inbox.tab_stop().as_deref() == Some(k.as_str()));
    let focus = FocusHandle::new();
    let wanted = move || key.with_untracked(|k| inbox.want.with(|w| w.as_deref() == Some(k.as_str())));
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            inbox.want.set(None);
        }
    });
    let i = Interaction::new();
    let (open_id, key_id) = (id.clone(), id);
    let word = move || {
        let s = status.get();
        matches!(
            s,
            BackgroundRunStatus::NeedsInput | BackgroundRunStatus::Failed | BackgroundRunStatus::Queued
        )
    };
    div()
        .named("run-inbox-row")
        .role(Role::ListItem)
        .interaction(i)
        .track_focus(focus)
        .focusable()
        .tab_stop(stop)
        .aria_current(move || selected().then_some(AriaCurrent::True))
        .aria_label(move || {
            run.with(|r| {
                let mut s = format!("{}, {}", r.title, r.status.label());
                if r.unread {
                    s.push_str(", unread");
                }
                Some(s)
            })
        })
        .position(Position::Relative)
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(10.0)
        .padding_left(28.0)
        .padding_right(10.0)
        .padding_y(10.0)
        .radius(move || c.get().radius.md)
        .cursor(Cursor::Pointer)
        .background(move || (selected() || i.hovered()).then(|| c.get().fill))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| inbox.open(&open_id))
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) {
                inbox.open(&key_id);
                return true;
            }
            [NamedKey::ArrowDown, NamedKey::ArrowUp, NamedKey::Home, NamedKey::End]
                .into_iter()
                .find(|k| ev.is(*k))
                .is_some_and(|k| inbox.step(&key_id, k))
        })
        .child(show(
            move || run.with(|r| r.unread),
            move || unread_dot(c).position(Position::Absolute).left(10.0).top(17.0),
        ))
        .child(div().padding_top(2.0).child(status_glyph(c, move || status.get())))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .min_width(0.0)
                        .child(
                            text_bound(move || run.with(|r| r.title.clone()))
                                .named("run-inbox-row-title")
                                .text_size(13.0)
                                .font_weight(500)
                                .nowrap(true)
                                .truncate(true)
                                .min_width(0.0)
                                .flex_grow(1.0),
                        )
                        .child(
                            show(word, move || {
                                text_bound(move || status.get().label().to_owned())
                                    .named("run-inbox-row-status")
                                    .text_size(12.0)
                                    .font_weight(move || {
                                        if status.get() == BackgroundRunStatus::Queued {
                                            400
                                        } else {
                                            600
                                        }
                                    })
                                    .nowrap(true)
                                    .text_color(move || match status.get() {
                                        BackgroundRunStatus::Failed => c.get().status.red.fg,
                                        BackgroundRunStatus::Queued => c.get().fg_subtle,
                                        _ => c.get().fg,
                                    })
                            })
                            .or_else(move || {
                                div()
                                    .named("run-inbox-row-time")
                                    .text_size(12.0)
                                    .flex_shrink(0.0)
                                    .child(elapsed(run))
                            }),
                        ),
                )
                .child(show(
                    move || run.with(|r| r.line().is_some()),
                    move || {
                        text_bound(move || run.with(|r| r.line().unwrap_or_default()))
                            .named("run-inbox-row-line")
                            .text_size(13.0)
                            .nowrap(true)
                            .truncate(true)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(show(
                    move || run.with(|r| r.context.is_some()),
                    move || {
                        text_bound(move || run.with(|r| r.context.clone().unwrap_or_default()))
                            .named("run-inbox-row-context")
                            .text_size(12.0)
                            .font_family(move || c.mono())
                            .nowrap(true)
                            .truncate(true)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
        .child(show(selected, move || {
            div()
                .aria_hidden(true)
                .icon_size(14.0)
                .padding_top(2.0)
                .text_color(move || c.get().fg_subtle)
                .child(icon(Icon::ChevronRight))
        }))
}

/// Nothing to list: no runs at all, or none under the filter.
fn empty(c: ChatcnHandle, data: Computed<RunInboxProps>) -> Div {
    let none = move || data.with(|p| p.runs.is_empty());
    div()
        .named("run-inbox-empty")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_y(32.0)
        .padding_x(48.0)
        .text_align(TextAlign::Center)
        .child(
            div()
                .aria_hidden(true)
                .icon_size(16.0)
                .text_color(move || c.get().fg_muted)
                .child(icon(Icon::Inbox)),
        )
        .child(
            text_bound(move || if none() { "No runs yet" } else { "Nothing here" }.to_owned())
                .text_size(13.0)
                .font_weight(500),
        )
        .child(
            text_bound(move || {
                if none() {
                    "Start a task in the background and it shows up here while you work on something else."
                } else {
                    "No runs match this filter."
                }
                .to_owned()
            })
            .text_size(12.0)
            .line_height(LineHeight::Px(20.0))
            .text_color(move || c.get().fg_muted),
        )
}

/// Three skeleton rows.
fn skeleton(c: ChatcnHandle) -> Div {
    let bar = move |w: f32| {
        shadcn::skeleton()
            .width(w)
            .height(10.0)
            .radius(999.0)
            .background(move || c.get().fill)
    };
    (0..3).fold(
        div()
            .named("run-inbox-loading")
            .role(Role::Status)
            .aria_label("Loading runs")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .padding_left(28.0)
            .padding_y(12.0),
        move |list, n| {
            list.child(
                div()
                    .named("run-inbox-skeleton")
                    .display(Display::Flex)
                    .gap(10.0)
                    .child(
                        shadcn::skeleton()
                            .size(14.0)
                            .radius(999.0)
                            .background(move || c.get().fill),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(10.0)
                            .child(div().display(Display::Flex).gap(8.0).child(bar(234.0)).child(bar(40.0)))
                            .child(bar(if n == 1 { 170.0 } else { 225.0 }))
                            .child(bar(112.0)),
                    ),
            )
        },
    )
}
