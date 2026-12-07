//! Group similar failures and inspect their frequency and sample traces.

use std::collections::{BTreeMap, HashMap, HashSet};

use gui::component::{
    each,
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{Mark, Sketch, col, fd64, fl, format_span_ms, narrow, panel, row, sketch};
use crate::agents::format_count;
use crate::read;
use crate::theme::use_chatcn;

/// Triage status of an error group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ErrorGroupStatus {
    /// Waiting for triage.
    #[default]
    New,
    /// Previously resolved and observed again.
    Regressed,
    /// Marked resolved.
    Resolved,
}

impl ErrorGroupStatus {
    fn label(self) -> &'static str {
        match self {
            Self::New => "New",
            Self::Regressed => "Regressed",
            Self::Resolved => "Resolved",
        }
    }
}

/// A sample failure in a trace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ErrorSample {
    /// Trace containing the error.
    pub trace_id: String,
    /// Original message.
    pub message: String,
    /// Unix milliseconds.
    pub at_ms: u64,
}

/// A raw error event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ErrorEvent {
    /// Error type.
    pub kind: String,
    /// Trace, timestamp and original message.
    pub sample: ErrorSample,
    /// Optional stack.
    pub stack: Option<String>,
}

/// A group of errors with the same signature.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ErrorGroup {
    /// Stable group id.
    pub id: String,
    /// Error type.
    pub kind: String,
    /// Normalized message.
    pub signature: String,
    /// Event count.
    pub count: u64,
    /// Number of distinct traces.
    pub traces: usize,
    /// First recorded occurrence in Unix milliseconds.
    pub first_seen: u64,
    /// Most recent occurrence in Unix milliseconds.
    pub last_seen: u64,
    /// Hourly counts, oldest first.
    pub histogram: Vec<u64>,
    /// Triage status.
    pub status: ErrorGroupStatus,
    /// Representative original errors.
    pub samples: Vec<ErrorSample>,
    /// Stack of a representative error.
    pub stack: Option<String>,
}

/// Group sort column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ErrorGroupSort {
    /// Highest event count first.
    #[default]
    Events,
    /// Most recent occurrence first.
    LastSeen,
    /// Most recent first occurrence first.
    FirstSeen,
}

/// Error groups and optional host actions.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ErrorGroupsProps {
    /// Groups to display.
    pub groups: Vec<ErrorGroup>,
    /// Reference time in Unix milliseconds.
    pub now: Option<u64>,
    /// Groups initially expanded.
    pub default_open: Vec<String>,
    /// Wait for the first result page.
    pub loading: bool,
    /// Name of the table.
    pub label: String,
    /// Locale for readouts.
    pub locale: String,
    /// Open a trace from a sample.
    pub on_open_trace: Option<Callback<String>>,
    /// Request a status change.
    pub on_status_change: Option<Callback<(String, ErrorGroupStatus)>>,
}

impl Default for ErrorGroupsProps {
    fn default() -> Self {
        Self {
            groups: Vec::new(),
            now: None,
            default_open: Vec::new(),
            loading: false,
            label: "Error groups".to_owned(),
            locale: "en".to_owned(),
            on_open_trace: None,
            on_status_change: None,
        }
    }
}

impl ErrorGroupsProps {
    setters!(groups: Vec<ErrorGroup>, now: Option<u64>, default_open: Vec<String>, loading: bool,
        label: String, locale: String);

    /// Set the host's trace opener.
    #[must_use]
    pub fn on_open_trace(mut self, action: impl Fn(String) + 'static) -> Self {
        self.on_open_trace = Some(Callback::new(action));
        self
    }

    /// Set the host's triage handler.
    #[must_use]
    pub fn on_status_change(mut self, action: impl Fn(String, ErrorGroupStatus) + 'static) -> Self {
        self.on_status_change = Some(Callback::new(move |(id, status)| action(id, status)));
        self
    }
}

/// An error table builder.
#[must_use]
pub struct ErrorGroups {
    props: Value<ErrorGroupsProps>,
    sort: Bind<ErrorGroupSort>,
}

/// Show grouped errors and their samples.
pub fn error_groups<M>(props: impl IntoValue<ErrorGroupsProps, M>) -> ErrorGroups {
    ErrorGroups {
        props: props.into_value(),
        sort: Bind::default(),
    }
}

impl ErrorGroups {
    bind_setters!(sort: ErrorGroupSort, sort_model, sort, default_sort, on_sort_change);
}

fn volatile(word: &str) -> Option<&'static str> {
    let trimmed = word.trim_matches(|ch: char| matches!(ch, ',' | '.' | ':' | ';' | '(' | ')' | '[' | ']'));
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        return Some("{url}");
    }
    if trimmed.parse::<f64>().is_ok() && trimmed.contains(|ch: char| ch.is_ascii_digit()) {
        return Some("{number}");
    }
    if trimmed.len() >= 8 && trimmed.bytes().all(|ch| ch.is_ascii_hexdigit()) {
        return Some("{hash}");
    }
    let looks_like_id = trimmed.len() >= 8
        && trimmed.contains(['-', '_'])
        && trimmed.bytes().any(|ch| ch.is_ascii_digit())
        && trimmed
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_'));
    looks_like_id.then_some("{id}")
}

/// Replace variable values in an error message prior to grouping.
#[must_use]
pub fn error_signature(message: &str) -> String {
    let mut cleaned = String::new();
    let mut rest = message;
    while let Some((position, delimiter)) = rest.char_indices().find(|(i, ch)| {
        matches!(ch, '\'' | '"' | '`')
            && rest
                .get(..*i)
                .and_then(|head| head.chars().next_back())
                .is_none_or(|previous| !previous.is_alphanumeric())
    }) {
        let Some(start) = rest.get(..position) else { break };
        let Some(tail) = rest.get(position.saturating_add(delimiter.len_utf8())..) else {
            break;
        };
        let mut escaped = false;
        let Some((end, _)) = tail.char_indices().find(|(_, ch)| {
            let matched = !escaped && *ch == delimiter;
            escaped = !escaped && *ch == '\\';
            matched
        }) else {
            break;
        };
        cleaned.push_str(start);
        cleaned.push_str(" {value} ");
        rest = tail.get(end.saturating_add(delimiter.len_utf8())..).unwrap_or_default();
    }
    cleaned.push_str(rest);
    cleaned
        .split_whitespace()
        .map(|word| volatile(word).unwrap_or(word))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Group events and fill their 24 hourly buckets relative to `now_ms`.
#[must_use]
pub fn group_errors(events: &[ErrorEvent], now_ms: u64) -> Vec<ErrorGroup> {
    let mut groups = BTreeMap::<(String, String), (ErrorGroup, HashSet<String>)>::new();
    for event in events {
        let key = (event.kind.clone(), error_signature(&event.sample.message));
        let (group, ids) = groups.entry(key.clone()).or_insert_with(|| {
            (
                ErrorGroup {
                    id: format!("{:?}/{:?}", key.0, key.1),
                    kind: key.0,
                    signature: key.1,
                    first_seen: event.sample.at_ms,
                    histogram: vec![0; 24],
                    ..ErrorGroup::default()
                },
                HashSet::new(),
            )
        });
        group.count = group.count.saturating_add(1);
        group.first_seen = group.first_seen.min(event.sample.at_ms);
        if event.sample.at_ms >= group.last_seen {
            group.last_seen = event.sample.at_ms;
            if event.stack.is_some() {
                group.stack.clone_from(&event.stack);
            }
        }
        if let Some(hour) = now_ms.checked_sub(event.sample.at_ms).map(|ms| ms / 3_600_000)
            && let Some(index) = 23_usize.checked_sub(usize::try_from(hour).unwrap_or(usize::MAX))
            && let Some(count) = group.histogram.get_mut(index)
        {
            *count = count.saturating_add(1);
        }
        if ids.insert(event.sample.trace_id.clone()) {
            group.samples.push(event.sample.clone());
        }
    }
    groups
        .into_values()
        .map(|(mut group, ids)| {
            group.traces = ids.len();
            group.samples.sort_by_key(|sample| std::cmp::Reverse(sample.at_ms));
            group
        })
        .collect()
}

fn age(at: u64, now: u64) -> String {
    format!("{} ago", format_span_ms(fd64(now.saturating_sub(at))))
}

impl IntoElement for ErrorGroups {
    fn into_element(self) -> Element {
        let Self { props, sort } = self;
        component(move || {
            let c = use_chatcn();
            let direct = props.clone();
            let defaults = gui::untrack(|| read(&props).default_open.into_iter().collect::<HashSet<_>>());
            let data = Computed::new(move || read(&props));
            let sort = use_model(sort);
            let opened = Signal::new(HashMap::<String, bool>::new());
            let ordered = Computed::new(move || data.with(|p| {
                let mut seen = HashSet::new();
                let mut groups = p.groups.iter().rev().filter(|group| seen.insert(group.id.as_str())).cloned().collect::<Vec<_>>();
                let sort = sort.get().unwrap_or_default();
                groups.sort_by(|a, b| match sort {
                    ErrorGroupSort::Events => b.count.cmp(&a.count),
                    ErrorGroupSort::LastSeen => b.last_seen.cmp(&a.last_seen),
                    ErrorGroupSort::FirstSeen => b.first_seen.cmp(&a.first_seen),
                }.then_with(|| a.id.cmp(&b.id)));
                groups
            }));
            let _prune = gui::watch(move || ordered.with(|items| items.iter().map(|g| g.id.clone()).collect::<HashSet<_>>()),
                move |ids, _| opened.update(|opened| opened.retain(|id, _| ids.contains(id))));
            let now = move || data.with(|p| p.now.unwrap_or_else(|| {
                let milliseconds = gui::clock::wall_time().duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |duration| duration.as_millis());
                u64::try_from(milliseconds).unwrap_or(u64::MAX)
            }));
            let header = |kind: ErrorGroupSort, words: &'static str| {
                // The header says how the table is sorted (`aria-sort`, every sort runs newest or most first).
                div().role(Role::ColumnHeader).width(94.0)
                    .aria_sort(move || {
                        (sort.get().unwrap_or_default() == kind).then_some(gui::element::SortDirection::Descending)
                    })
                    .child(button(ButtonVariant::Ghost, ButtonSize::Sm).child(text(words)).into_div()
                        .on_click(move |_| sort.set(kind)))
            };
            panel(c, "error-groups").padding(12.0).gap(6.0)
                .child(text_bound(move || data.with(|p| p.label.clone())).font_weight(600))
                .child(show(move || data.with(|p| p.loading), || shadcn::skeleton().height(95.0)))
                .child(show(move || !data.with(|p| p.loading) && ordered.with(Vec::is_empty), || text("No errors recorded")))
                .child(col(4.0).role(Role::Table).aria_label(move || Some(data.with(|p| p.label.clone())))
                    .child(row(6.0).role(Role::Row)
                        .child(text("Signature").role(Role::ColumnHeader).flex_grow(1.0))
                        .child(text("Trend").role(Role::ColumnHeader).width(112.0))
                        .child(header(ErrorGroupSort::Events, "Events"))
                        .child(header(ErrorGroupSort::FirstSeen, "First seen"))
                        .child(header(ErrorGroupSort::LastSeen, "Last seen")))
                    .child(each(move || ordered.get(), |group: &ErrorGroup| group.id.clone(), move |item| {
                        let id = item.key();
                        let click_id = id.clone();
                        let initially = defaults.contains(&id);
                        let open = move || opened.with(|open| open.get(&id).copied().unwrap_or(initially));
                        let read_group = move || item.with_item(Clone::clone);
                        let disclosure = open.clone();
                        let toggle = open.clone();
                        let details = read_group;
                        let trend_words = read_group;
                        let trend_marks = read_group;
                        let name = read_group;
                        let events = read_group;
                        let first = read_group;
                        let last = read_group;
                        let direct = direct.clone();
                        col(6.0).named("error-groups-group")
                            .child(row(6.0).role(Role::Row).min_height(38.0)
                                .child(div().role(Role::Cell).flex_grow(1.0).min_width(0.0)
                                    .child(button(ButtonVariant::Ghost, ButtonSize::Sm).child(text_bound(move || {
                                        let group = name();
                                        format!("{} · {} · {}", group.status.label(), group.kind, group.signature)
                                    })).into_div().named("error-groups-disclose")
                                        .aria_expanded(move || Some(disclosure()))
                                        .on_click(move |_| {
                                            let value = !gui::untrack(&toggle);
                                            opened.update(|opened| { opened.insert(click_id.clone(), value); });
                                        })))
                                .child(div().role(Role::Image).width(112.0).height(30.0)
                                    .aria_label(move || {
                                        let group = trend_words();
                                        let total = group.histogram.iter().fold(0_u64, |a, b| a.saturating_add(*b));
                                        let busiest = group.histogram.iter().copied().max().unwrap_or_default();
                                        Some(format!("{total} events in the last 24 hours, busiest hour {busiest}"))
                                    }).child(sketch(move || {
                                        let group = trend_marks();
                                        let top = fd64(group.histogram.iter().copied().max().unwrap_or(1)).max(1.0);
                                        let length = fl(group.histogram.len()).max(1.0);
                                        let marks = group.histogram.iter().enumerate().map(|(index, count)| {
                                            let x = fl(index.saturating_add(1)) / length;
                                            let color = if index.saturating_add(1) == group.histogram.len() { c.get().fg } else { c.get().status.blue.fg };
                                            Mark::Line { pts: vec![(x, 1.0), (x, 1.0 - narrow(fd64(*count) / top))], color, width: 2.0, dash: None }
                                        }).collect();
                                        Sketch { marks, relative: true }
                                    })))
                                .child(text_bound(move || format_count(events().count)).role(Role::Cell).width(94.0))
                                .child(text_bound(move || age(first().first_seen, now())).role(Role::Cell).width(94.0))
                                .child(text_bound(move || age(last().last_seen, now())).role(Role::Cell).width(94.0)))
                            .child(show(open, move || {
                                let callbacks = direct.clone();
                                let buttons = direct.clone();
                                let handler = direct.clone();
                                let stack = details;
                                let samples = details;
                                let action_group = details;
                                let status_group = details;
                                col(6.0).padding(8.0)
                                    .child(text_bound(move || format!("{} traces", details().traces)))
                                    .child(each(move || samples().samples, |sample: &ErrorSample| sample.trace_id.clone(), move |sample| {
                                        let click = callbacks.clone();
                                        let presence = callbacks.clone();
                                        let id = sample.key();
                                        row(8.0)
                                            .child(button(ButtonVariant::Ghost, ButtonSize::Sm).child(text(id.clone())).into_div()
                                                .disabled(move || read(&presence).on_open_trace.is_none())
                                                .on_click(move |_| {
                                                    if let Some(open) = gui::untrack(|| read(&click).on_open_trace) { open.call(id.clone()); }
                                                }))
                                            .child(text_bound(move || sample.with_item(|sample| sample.message.clone())))
                                    }))
                                    .child(text_bound(move || stack().stack.unwrap_or_default()).font_family(move || c.mono()))
                                    .child(show(move || read(&buttons).on_status_change.is_some(), move || {
                                        let group = action_group;
                                        let direct = handler.clone();
                                        let status = status_group;
                                        button(ButtonVariant::Outline, ButtonSize::Sm).child(text_bound(move || {
                                            if status().status == ErrorGroupStatus::Resolved { "Reopen".to_owned() } else { "Resolve".to_owned() }
                                        })).into_div().named("error-groups-status")
                                            .on_click(move |_| {
                                                let group = gui::untrack(group);
                                                let next = if group.status == ErrorGroupStatus::Resolved { ErrorGroupStatus::New } else { ErrorGroupStatus::Resolved };
                                                if let Some(action) = gui::untrack(|| read(&direct).on_status_change) { action.call((group.id, next)); }
                                            })
                                    }))
                            }))
                    })))
        }).into_element()
    }
}
