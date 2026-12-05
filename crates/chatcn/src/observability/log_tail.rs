//! A windowed stream of structured log lines.

use std::collections::HashSet;
use std::rc::Rc;

use gui::component::{
    each, on_mounted,
    once::{component, use_model},
    show,
};
use gui::list::{ListState, virtual_each_in};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Element, Key, Live, NamedKey, Role, Signal, Toggled, div, key_of, span, text, text_bound,
    text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{panel, row};
use crate::theme::use_chatcn;
use crate::{Json, read};

/// Severity of a log message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LogLevel {
    /// Diagnostic detail.
    Debug,
    /// Ordinary status.
    #[default]
    Info,
    /// An unexpected result.
    Warn,
    /// A failed operation.
    Error,
}

impl LogLevel {
    const ALL: [Self; 4] = [Self::Debug, Self::Info, Self::Warn, Self::Error];

    /// Spoken level name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Debug => "Debug",
            Self::Info => "Info",
            Self::Warn => "Warning",
            Self::Error => "Error",
        }
    }
}

/// The stream connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogStatus {
    /// Waiting for a connection.
    Connecting,
    /// Receiving new lines.
    #[default]
    Live,
    /// Can be reconnected.
    Disconnected,
    /// No further lines will arrive.
    Ended,
}

impl LogStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Connecting => "Connecting",
            Self::Live => "Live",
            Self::Disconnected => "Disconnected",
            Self::Ended => "Ended",
        }
    }
}

/// One structured log line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogLine {
    /// Stable line id.
    pub id: String,
    /// Display timestamp.
    pub ts: String,
    /// Severity.
    pub level: LogLevel,
    /// Component or worker that emitted it.
    pub source: Option<String>,
    /// Message body.
    pub message: String,
    /// Additional searchable fields.
    pub fields: Option<Json>,
}

/// Stream data and viewport settings.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LogTailProps {
    /// Lines in arrival order.
    pub lines: Vec<LogLine>,
    /// Connection state.
    pub status: LogStatus,
    /// Search query at mount.
    pub default_query: String,
    /// Number of lines retained.
    pub max_lines: usize,
    /// Height of the viewport.
    pub height: f32,
    /// Show the initial placeholder.
    pub loading: bool,
    /// Name of the log region.
    pub label: String,
    /// Reconnect the stream.
    pub on_reconnect: Option<Callback<()>>,
}

impl Default for LogTailProps {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            status: LogStatus::Live,
            default_query: String::new(),
            max_lines: 5_000,
            height: 360.0,
            loading: false,
            label: "Log tail".to_owned(),
            on_reconnect: None,
        }
    }
}

impl LogTailProps {
    setters!(lines: Vec<LogLine>, status: LogStatus, default_query: String, max_lines: usize,
        height: f32, loading: bool, label: String);

    /// Set the action available while disconnected.
    #[must_use]
    pub fn on_reconnect(mut self, action: impl Fn() + 'static) -> Self {
        self.on_reconnect = Some(Callback::new(move |()| action()));
        self
    }
}

/// A log tail builder.
#[must_use]
pub struct LogTail {
    props: Value<LogTailProps>,
    levels: Bind<Vec<LogLevel>>,
}

/// Show a live stream with a windowed viewport.
pub fn log_tail<M>(props: impl IntoValue<LogTailProps, M>) -> LogTail {
    LogTail {
        props: props.into_value(),
        levels: Bind::default_value(LogLevel::ALL.to_vec()),
    }
}

impl LogTail {
    bind_setters!(levels: Vec<LogLevel>, levels_model, levels, default_levels, on_levels_change);
}

fn content(line: &LogLine) -> String {
    let mut words = line
        .source
        .as_ref()
        .map_or_else(String::new, |source| format!("{source} · "));
    words.push_str(&line.message);
    if let Some(fields) = &line.fields {
        words.push(' ');
        words.push_str(&fields.to_string());
    }
    words
}

fn highlight(text: &str, query: &str, ink: gui::Color) -> Vec<gui::Span> {
    if query.is_empty() {
        return vec![span(text)];
    }
    let mut lower = String::new();
    let mut map = Vec::new();
    for (index, ch) in text.char_indices() {
        map.push((lower.len(), index));
        lower.extend(ch.to_lowercase());
    }
    map.push((lower.len(), text.len()));
    let mut out = Vec::new();
    let mut last = 0;
    for (start, matched) in lower.match_indices(query) {
        let end = start.saturating_add(matched.len());
        let from = map.partition_point(|(lower, _)| *lower <= start).saturating_sub(1);
        let to = map.partition_point(|(lower, _)| *lower < end);
        let bounds = map.get(from).zip(map.get(to));
        let Some(((_, from), (_, to))) = bounds else { continue };
        let from = (*from).max(last);
        if let (Some(before), Some(hit)) = (text.get(last..from), text.get(from..*to)) {
            out.push(span(before));
            out.push(span(hit).text_color(ink));
            last = *to;
        }
    }
    out.push(span(text.get(last..).unwrap_or_default()));
    out
}

#[derive(Clone, PartialEq)]
struct HeldLines {
    lines: Rc<Vec<LogLine>>,
    paused: bool,
}

impl IntoElement for LogTail {
    fn into_element(self) -> Element {
        let Self { props, levels } = self;
        component(move || {
            let c = use_chatcn();
            let latest = props.clone();
            let reconnect = props.clone();
            let query = Signal::new(gui::untrack(|| read(&props).default_query));
            let data = Computed::new(move || read(&props));
            let levels = use_model(levels);
            let list = ListState::new(28.0);
            let live = Computed::new(move || {
                data.with(|p| {
                    let mut seen = HashSet::new();
                    let mut lines = p
                        .lines
                        .iter()
                        .rev()
                        .filter(|line| seen.insert(line.id.as_str()))
                        .take(p.max_lines)
                        .cloned()
                        .collect::<Vec<_>>();
                    lines.reverse();
                    Rc::new(lines)
                })
            });
            let held = Signal::new(None::<HeldLines>);
            let unseen = Signal::new(0_usize);
            let source = Computed::new(move || {
                held.with(|held| held.as_ref().map(|snapshot| Rc::clone(&snapshot.lines)))
                    .unwrap_or_else(|| live.get())
            });
            let paused = move || held.with(|held| held.as_ref().is_some_and(|snapshot| snapshot.paused));
            let hold_view = move || {
                if held.with_untracked(Option::is_none) {
                    held.set(Some(HeldLines {
                        lines: live.get_untracked(),
                        paused: false,
                    }));
                }
            };
            let needle = Computed::new(move || query.with(|q| q.trim().to_lowercase()));
            let filtered = Computed::new(move || {
                let source = source.get();
                let levels = levels.get().unwrap_or_default();
                let needle = needle.get();
                let indices = source
                    .iter()
                    .enumerate()
                    .filter(|(_, line)| {
                        levels.contains(&line.level)
                            && (needle.is_empty() || content(line).to_lowercase().contains(&needle))
                    })
                    .map(|(index, _)| index)
                    .collect::<Vec<_>>();
                (source, Rc::new(indices))
            });
            let count = move || filtered.with(|(_, indices)| u64::try_from(indices.len()).unwrap_or(u64::MAX));
            let at = move |index| {
                filtered.with(|(source, indices)| {
                    usize::try_from(index)
                        .ok()
                        .and_then(|i| indices.get(i))
                        .and_then(|i| source.get(*i))
                        .cloned()
                })
            };
            let follow = move || {
                held.set(None);
                unseen.set(0);
                list.scroll_to_end();
            };
            let _new = gui::watch(
                move || live.get(),
                move |new, old| {
                    if held.with_untracked(Option::is_some) {
                        let previous_ids = old.iter().map(|line| line.id.as_str()).collect::<HashSet<_>>();
                        let incoming = new
                            .iter()
                            .filter(|line| !previous_ids.contains(line.id.as_str()))
                            .count();
                        unseen.update(|count| *count = count.saturating_add(incoming));
                    } else {
                        list.scroll_to_end();
                    }
                },
            );
            on_mounted(move || list.scroll_to_end());
            let viewport = virtual_each_in(
                &list,
                count,
                move |index| {
                    filtered.with(|(source, indices)| {
                        usize::try_from(index)
                            .ok()
                            .and_then(|i| indices.get(i))
                            .and_then(|i| source.get(*i))
                            .map_or(index, |line| key_of(&line.id))
                    })
                },
                move |item| {
                    let line = move || at(item.index()).unwrap_or_default();
                    let is_loud = move || matches!(line().level, LogLevel::Warn | LogLevel::Error);
                    row(8.0)
                        .named("log-tail-line")
                        .height(28.0)
                        .padding_x(8.0)
                        .text_color(move || match line().level {
                            LogLevel::Warn => c.get().status.amber.fg,
                            LogLevel::Error => c.get().status.red.fg,
                            _ => c.get().fg_muted,
                        })
                        .child(text_bound(move || line().ts).width(84.0).font_family(move || c.mono()))
                        .child(
                            text_bound(move || {
                                let label = line().level.label();
                                if is_loud() {
                                    format!("! {label}")
                                } else {
                                    label.to_owned()
                                }
                            })
                            .width(68.0),
                        )
                        .child(
                            text_spans(move || highlight(&content(&line()), &needle.get(), c.get().status.amber.fg))
                                .text_color(move || c.get().fg)
                                .font_family(move || c.mono())
                                .truncate(true)
                                .min_width(0.0),
                        )
                },
                |viewport| {
                    viewport
                        .named("log-tail-scroll")
                        .role(Role::Log)
                        .aria_live(Live::Off)
                        .aria_label(move || Some(data.with(|p| p.label.clone())))
                        .focusable()
                        .on_wheel(move |event| {
                            if event.dy < 0.0 {
                                hold_view();
                            }
                            false
                        })
                        .on_key_down(move |event| {
                            let anchor = gui::untrack(|| list.anchor().row);
                            let page = super::parts::floor_count(f64::from(list.viewport_height()) / 28.0);
                            let page = u64::try_from(page).unwrap_or(1).max(1);
                            let next = match event.key {
                                Key::Named(NamedKey::ArrowUp) => anchor.saturating_sub(1),
                                Key::Named(NamedKey::ArrowDown) => anchor.saturating_add(1),
                                Key::Named(NamedKey::PageUp) => anchor.saturating_sub(page),
                                Key::Named(NamedKey::PageDown) => anchor.saturating_add(page),
                                Key::Named(NamedKey::Home) => 0,
                                Key::Named(NamedKey::End) => {
                                    follow();
                                    return true;
                                }
                                _ => return false,
                            };
                            if next < anchor {
                                hold_view();
                            }
                            list.scroll_to_row(next.min(gui::untrack(count).saturating_sub(1)));
                            true
                        })
                },
            )
            .height(move || data.with(|p| p.height).max(28.0));
            panel(c, "log-tail")
                .padding(12.0)
                .gap(8.0)
                .child(
                    row(8.0)
                        .child(
                            div()
                                .role(Role::Status)
                                .aria_live(Live::Polite)
                                .child(text_bound(move || {
                                    if paused() {
                                        "Paused".to_owned()
                                    } else {
                                        data.with(|p| p.status.label().to_owned())
                                    }
                                })),
                        )
                        .child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .child(text_bound(move || {
                                    if paused() {
                                        "Resume".to_owned()
                                    } else {
                                        "Pause".to_owned()
                                    }
                                }))
                                .into_div()
                                .named("log-tail-pause")
                                .on_click(move |_| {
                                    if gui::untrack(paused) {
                                        follow();
                                    } else {
                                        held.set(Some(HeldLines {
                                            lines: source.get_untracked(),
                                            paused: true,
                                        }));
                                    }
                                }),
                        )
                        .child(show(
                            move || {
                                read(&reconnect).status == LogStatus::Disconnected
                                    && read(&reconnect).on_reconnect.is_some()
                            },
                            move || {
                                let latest = latest.clone();
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .child(text("Reconnect"))
                                    .into_div()
                                    .on_click(move |_| {
                                        if let Some(reconnect) = gui::untrack(|| {
                                            let props = read(&latest);
                                            (props.status == LogStatus::Disconnected)
                                                .then_some(props.on_reconnect)
                                                .flatten()
                                        }) {
                                            reconnect.call(());
                                        }
                                    })
                            },
                        )),
                )
                .child(row(4.0).child(each(
                    || LogLevel::ALL.to_vec(),
                    |level| *level,
                    move |item| {
                        let level = item.key();
                        let kept = move || levels.with(|levels| levels.contains(&level)).unwrap_or_default();
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .child(text_bound(move || {
                                let count =
                                    source.with(|source| source.iter().filter(|line| line.level == level).count());
                                format!("{} {count}", level.label())
                            }))
                            .into_div()
                            .aria_pressed(move || Some(if kept() { Toggled::True } else { Toggled::False }))
                            .on_click(move |_| {
                                levels.update(|levels| {
                                    if levels.contains(&level) {
                                        levels.retain(|item| *item != level);
                                    } else {
                                        levels.push(level);
                                    }
                                })
                            })
                    },
                )))
                .child(
                    shadcn::input()
                        .model(query)
                        .named("log-tail-query")
                        .placeholder("Search logs")
                        .map(move |input| {
                            input.aria_label("Search logs").on_key_down(move |event| {
                                if event.is(NamedKey::Escape) {
                                    query.set(String::new());
                                    true
                                } else {
                                    false
                                }
                            })
                        }),
                )
                .child(show(
                    move || data.with(|p| p.loading),
                    || shadcn::skeleton().height(90.0),
                ))
                .child(show(
                    move || !data.with(|p| p.loading) && count() == 0,
                    move || {
                        text_bound(move || {
                            if source.with(|source| source.is_empty()) {
                                "Waiting for logs".to_owned()
                            } else {
                                "No matching logs".to_owned()
                            }
                        })
                    },
                ))
                .child(viewport)
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            let removed = p.lines.len().saturating_sub(p.max_lines);
                            if removed > 0 {
                                format!("{removed} older lines omitted")
                            } else {
                                String::new()
                            }
                        })
                    })
                    .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || held.with(Option::is_some),
                    move || {
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .child(text_bound(move || format!("Jump to live · {} new", unseen.get())))
                            .into_div()
                            .named("log-tail-live")
                            .on_click(move |_| follow())
                            .animation(crate::motion::fade_in(crate::motion::FAST))
                    },
                ))
        })
        .into_element()
    }
}
