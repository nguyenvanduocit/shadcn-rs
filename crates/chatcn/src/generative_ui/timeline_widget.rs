//! Timeline widget: events in order (an incident, an itinerary) or the steps of a plan, as an ordered list on one
//! rail.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{AriaCurrent, Computed, Div, Element, Icon, Role, div, icon, text_bound};

use super::parts::{block, card_of, quiet_text, title_text};
use crate::research::selection_toolbar::slide_in;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a step stands. Events may carry one too (an incident's resolved step reads done).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimelineStatus {
    /// Finished.
    Done,
    /// Happening now.
    Current,
    /// Still to come.
    Upcoming,
    /// Passed over.
    Skipped,
    /// Went wrong.
    Failed,
}

impl TimelineStatus {
    /// The status a spec names, if any.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name.trim().to_ascii_lowercase().as_str() {
            "done" | "complete" | "completed" | "success" => Self::Done,
            "current" | "active" | "running" | "in-progress" | "in_progress" => Self::Current,
            "upcoming" | "pending" | "todo" => Self::Upcoming,
            "skipped" => Self::Skipped,
            "failed" | "error" => Self::Failed,
            _ => return None,
        })
    }

    /// In words, as a reader hears it.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Current => "current",
            Self::Upcoming => "upcoming",
            Self::Skipped => "skipped",
            Self::Failed => "failed",
        }
    }
}

/// Events in time, or the steps of a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimelineVariant {
    /// What happened, with times.
    #[default]
    Events,
    /// A plan's steps with their status.
    Steps,
}

/// One entry.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct TimelineItem {
    /// Its identity across updates.
    pub id: String,
    /// What happened.
    pub title: String,
    /// When ("09:12").
    pub time: Option<String>,
    /// More.
    pub description: Option<String>,
    /// A quiet tag ("PagerDuty").
    pub meta: Option<String>,
    /// Where it stands.
    pub status: Option<TimelineStatus>,
    /// The heading it sits under (a day of an itinerary).
    pub group: Option<String>,
}

impl TimelineItem {
    /// Entry `id` titled `title`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            ..Self::default()
        }
    }

    setters!(
        time: Option<String>,
        description: Option<String>,
        meta: Option<String>,
        status: Option<TimelineStatus>,
        group: Option<String>,
    );

    /// What a reader hears for it: "Step 2 of 4, current: Run migrations".
    #[must_use]
    pub fn words(&self, variant: TimelineVariant, index: usize, of: usize) -> String {
        match variant {
            TimelineVariant::Steps => {
                let st = self.status.unwrap_or(TimelineStatus::Upcoming).words();
                format!("Step {} of {of}, {st}: {}", index.saturating_add(1), self.title)
            }
            TimelineVariant::Events => {
                let at = self.time.as_ref().map(|t| format!("{t}, ")).unwrap_or_default();
                let st = self.status.map(|s| format!(", {}", s.words())).unwrap_or_default();
                format!("{at}{}{st}", self.title)
            }
        }
    }
}

/// A timeline.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct TimelineWidgetProps {
    /// A heading.
    pub title: Option<String>,
    /// The entries, in order.
    pub items: Vec<TimelineItem>,
    /// Events or steps.
    pub variant: TimelineVariant,
    /// How many entries are coming: reserved rows while it streams or loads.
    pub expected_count: Option<usize>,
    /// Skeleton rows only.
    pub loading: bool,
    /// Still arriving: new entries rise in once.
    pub streaming: bool,
    /// Drawn as plain, not in a card.
    pub plain: bool,
}

impl TimelineWidgetProps {
    /// A timeline of `items`.
    #[must_use]
    pub fn new(items: Vec<TimelineItem>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }

    setters!(
        title: Option<String>,
        items: Vec<TimelineItem>,
        variant: TimelineVariant,
        expected_count: Option<usize>,
        loading: bool,
        streaming: bool,
        plain: bool,
    );
}

/// One row of the rail: a group heading, or an entry with its index among entries.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Line {
    Heading(String),
    Entry(usize, TimelineItem),
}

fn lines(p: &TimelineWidgetProps) -> Vec<Line> {
    let mut out = Vec::new();
    let mut last: Option<&String> = None;
    let items = if p.loading { &[][..] } else { p.items.as_slice() };
    for (i, it) in items.iter().enumerate() {
        if let Some(g) = &it.group
            && last != Some(g)
        {
            out.push(Line::Heading(g.clone()));
        }
        last = it.group.as_ref();
        out.push(Line::Entry(i, it.clone()));
    }
    out
}

/// A timeline widget showing `props` (a value, or a closure).
pub fn timeline_widget<M>(props: impl IntoValue<TimelineWidgetProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let reserved = move || {
            data.with(|p| {
                let have = if p.loading { 0 } else { p.items.len() };
                let want = p.expected_count.unwrap_or(if p.loading { 3 } else { 0 });
                if p.loading || p.streaming {
                    (have..want).collect::<Vec<_>>()
                } else {
                    Vec::new()
                }
            })
        };
        card_of(c, "timeline-widget", move || data.with(|p| p.plain), 16.0)
            // Still loading or streaming in (`aria-busy`).
            .aria_busy(move || data.with(|p| p.loading || p.streaming))
            .gap(12.0)
            .child(show(
                move || data.with(|p| p.title.is_some()),
                move || {
                    title_text(c, "timeline-widget-title", move || {
                        data.with(|p| p.title.clone().unwrap_or_default())
                    })
                },
            ))
            .child(
                div()
                    .named("timeline-widget-list")
                    .role(Role::List)
                    .aria_label(move || data.with(|p| p.title.clone()))
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(each(
                        move || data.with(lines),
                        |l: &Line| match l {
                            Line::Heading(g) => format!("g:{g}"),
                            Line::Entry(i, it) => format!("e:{i}:{}", it.id),
                        },
                        move |row| {
                            if row.with_item(|l| matches!(l, Line::Heading(_))) {
                                return quiet_text(c, "timeline-widget-group", move || {
                                    row.with_item(|l| match l {
                                        Line::Heading(g) => g.clone(),
                                        Line::Entry(..) => String::new(),
                                    })
                                })
                                .role(Role::Heading)
                                .font_weight(500)
                                .padding_top(6.0)
                                .padding_bottom(6.0)
                                .into_element();
                            }
                            entry(c, data, row).into_element()
                        },
                    ))
                    .child(each(
                        reserved,
                        |i: &usize| *i,
                        move |_| {
                            div()
                                .named("timeline-widget-reserved")
                                .aria_hidden(true)
                                .display(Display::Flex)
                                .gap(12.0)
                                .padding_bottom(14.0)
                                .child(block(c, Some(12.0), 12.0).radius(6.0))
                                .child(
                                    div()
                                        .flex_grow(1.0)
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .gap(6.0)
                                        .child(block(c, Some(180.0), 12.0))
                                        .child(block(c, Some(120.0), 10.0)),
                                )
                        },
                    )),
            )
    })
    .into_element()
}

fn entry(c: ChatcnHandle, data: Computed<TimelineWidgetProps>, row: gui::component::Row<Line, String>) -> Div {
    let item = move |f: fn(&TimelineItem) -> Option<String>| {
        move || {
            row.with_item(|l| match l {
                Line::Entry(_, it) => f(it),
                Line::Heading(_) => None,
            })
        }
    };
    let status = move || {
        row.with_item(|l| match l {
            Line::Entry(_, it) => it.status,
            Line::Heading(_) => None,
        })
    };
    let steps = move || data.with(|p| p.variant == TimelineVariant::Steps);
    let last = move || {
        let n = data.with(|p| p.items.len());
        let more = data.with(|p| p.streaming && p.expected_count.is_some_and(|e| e > n));
        row.with_item(|l| matches!(l, Line::Entry(i, _) if i.saturating_add(1) == n)) && !more
    };
    let tone = move || {
        let s = c.get();
        match status() {
            Some(TimelineStatus::Done) => s.status.green.fg,
            Some(TimelineStatus::Current) => s.status.blue.fg,
            Some(TimelineStatus::Failed) => s.status.red.fg,
            Some(TimelineStatus::Skipped | TimelineStatus::Upcoming) | None => s.border_strong,
        }
    };
    // Entries that stream in rise once; a timeline that mounts finished appears at once.
    let rise = gui::untrack(|| data.with(|p| p.streaming));
    let el = div()
        .named("timeline-widget-item")
        .role(Role::ListItem)
        .aria_label(move || {
            let (n, variant) = data.with(|p| (p.items.len(), p.variant));
            row.with_item(|l| match l {
                Line::Entry(i, it) => Some(it.words(variant, *i, n)),
                Line::Heading(_) => None,
            })
        })
        .aria_current(move || (steps() && status() == Some(TimelineStatus::Current)).then_some(AriaCurrent::Step))
        .display(Display::Flex)
        .gap(12.0)
        .child(
            // The rail: a dot (a mark for steps), then the line down to the next entry.
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::Center)
                .width(14.0)
                .flex_shrink(0.0)
                .child(
                    div()
                        .named("timeline-widget-dot")
                        .margin_top(3.0)
                        .width(12.0)
                        .height(12.0)
                        .radius(6.0)
                        .border(move || {
                            if status() == Some(TimelineStatus::Current) {
                                3.0
                            } else {
                                2.0
                            }
                        })
                        .border_color(tone)
                        .background(move || {
                            matches!(status(), Some(TimelineStatus::Done | TimelineStatus::Failed))
                                .then(tone)
                                .or_else(|| Some(c.get().card))
                        })
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .text_color(move || c.get().card)
                        .child(show(
                            move || steps() && status() == Some(TimelineStatus::Done),
                            || icon(Icon::Check).size(8.0).stroke_width(3.0),
                        )),
                )
                .child(show(
                    move || !last(),
                    move || {
                        div()
                            .named("timeline-widget-rail")
                            .width(1.0)
                            .flex_grow(1.0)
                            .margin_top(2.0)
                            .margin_bottom(2.0)
                            .min_height(10.0)
                            .background(move || c.get().border)
                    },
                )),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .padding_bottom(move || if last() { 0.0 } else { 14.0 })
                .opacity(move || {
                    if status() == Some(TimelineStatus::Skipped) {
                        0.6
                    } else {
                        1.0
                    }
                })
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .align_items(Align::Baseline)
                        .child(show(
                            move || item(|it| it.time.clone())().is_some(),
                            move || {
                                text_bound(move || item(|it| it.time.clone())().unwrap_or_default())
                                    .named("timeline-widget-time")
                                    .aria_hidden(true)
                                    .font_family(move || c.mono())
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted)
                            },
                        ))
                        .child(
                            text_bound(move || item(|it| Some(it.title.clone()))().unwrap_or_default())
                                .named("timeline-widget-item-title")
                                .aria_hidden(true)
                                .text_size(13.0)
                                .font_weight(500)
                                .line_through(move || status() == Some(TimelineStatus::Skipped)),
                        ),
                )
                .child(show(
                    move || item(|it| it.description.clone())().is_some(),
                    move || {
                        quiet_text(c, "timeline-widget-description", move || {
                            item(|it| it.description.clone())().unwrap_or_default()
                        })
                    },
                ))
                .child(show(
                    move || item(|it| it.meta.clone())().is_some(),
                    move || {
                        text_bound(move || item(|it| it.meta.clone())().unwrap_or_default())
                            .named("timeline-widget-meta")
                            .text_size(11.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        );
    if rise { el.animation(slide_in()) } else { el }
}
