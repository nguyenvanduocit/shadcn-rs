//! Windowed trace tree with a shared time axis.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gui::component::{
    dynamic_view,
    once::{component, use_model},
    show,
};
use gui::element::key_of;
use gui::list::{ListState, virtual_each_in};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Element, FocusHandle, Icon, Key, NamedKey, Role, Signal, div, icon, text_bound};

use crate::agents::format_count;
use crate::theme::use_chatcn;

use super::parts::{
    SpanRow, SpanStatus, TraceSpan, fl, format_span_ms, format_usd, narrow, panel, row, segmented, span_rows,
};

/// Optional numeric columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaterfallColumns {
    /// Show the token count or its column label.
    pub tokens: bool,
    /// Show cost or its column label.
    pub cost: bool,
}

impl Default for WaterfallColumns {
    fn default() -> Self {
        Self {
            tokens: true,
            cost: true,
        }
    }
}

/// Labels used by the waterfall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaterfallLabels {
    /// Name at the top of the waterfall.
    pub title: String,
    /// Name of the span column.
    pub span: String,
    /// Name of the duration column.
    pub duration: String,
    /// Show the token count or its column label.
    pub tokens: String,
    /// Show cost or its column label.
    pub cost: String,
    /// Show the loading state or override its label.
    pub loading: String,
    /// Message shown when there are no spans.
    pub empty: String,
}

impl Default for WaterfallLabels {
    fn default() -> Self {
        Self {
            title: "Trace waterfall".to_owned(),
            span: "Span".to_owned(),
            duration: "Duration".to_owned(),
            tokens: "Tokens".to_owned(),
            cost: "Cost".to_owned(),
            loading: "Loading trace…".to_owned(),
            empty: "No spans yet".to_owned(),
        }
    }
}

/// Trace data and viewport settings.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TraceWaterfallProps {
    /// Recorded spans in the trace.
    pub spans: Vec<TraceSpan>,
    /// Update the axis as running spans grow.
    pub live: bool,
    /// Start time on the gui monotonic clock.
    pub started_at: Option<Duration>,
    /// Number of levels initially open, or all when absent.
    pub default_depth: Option<usize>,
    /// Optional numeric columns.
    pub columns: WaterfallColumns,
    /// Viewport height in pixels.
    pub max_height: f32,
    /// Show the loading state or override its label.
    pub loading: bool,
    /// Trace metadata beside the caption.
    pub meta: String,
    /// Labels used in the header and empty states.
    pub labels: WaterfallLabels,
    /// Locale for the readout.
    pub locale: String,
}

impl Default for TraceWaterfallProps {
    fn default() -> Self {
        Self {
            spans: Vec::new(),
            live: false,
            started_at: None,
            default_depth: None,
            columns: WaterfallColumns::default(),
            max_height: 440.0,
            loading: false,
            meta: String::new(),
            labels: WaterfallLabels::default(),
            locale: "en".to_owned(),
        }
    }
}

impl TraceWaterfallProps {
    setters!(
        spans: Vec<TraceSpan>, live: bool, started_at: Option<Duration>, default_depth: Option<usize>,
        columns: WaterfallColumns, max_height: f32, loading: bool, meta: String,
        labels: WaterfallLabels, locale: String,
    );
}

/// A trace waterfall being built.
#[must_use]
pub struct TraceWaterfall {
    props: Value<TraceWaterfallProps>,
    selection: Bind<Option<String>>,
}

/// Show spans on a shared axis.
pub fn trace_waterfall<M>(props: impl IntoValue<TraceWaterfallProps, M>) -> TraceWaterfall {
    TraceWaterfall {
        props: props.into_value(),
        selection: Bind::default(),
    }
}

impl TraceWaterfall {
    bind_setters!(selection: Option<String>, selected_id_model, selected_id, default_selected_id, on_select);
}

pub(crate) fn latest_spans(spans: &[TraceSpan]) -> Vec<TraceSpan> {
    let mut ids = HashSet::new();
    let mut result = spans
        .iter()
        .rev()
        .filter(|span| ids.insert(span.id.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    result.reverse();
    result
}

fn visible(rows: &[SpanRow], default_depth: Option<usize>, overrides: &HashMap<String, bool>) -> Vec<usize> {
    let mut output = Vec::new();
    let mut hidden_below = None;
    for (index, span) in rows.iter().enumerate() {
        if hidden_below.is_some_and(|depth| span.depth > depth) {
            continue;
        }
        let open = overrides
            .get(&span.id)
            .copied()
            .unwrap_or_else(|| default_depth.is_none_or(|limit| span.depth.saturating_add(1) < limit));
        hidden_below = (!open).then_some(span.depth);
        output.push(index);
    }
    output
}

fn timeline_end(ms: f64) -> f64 {
    let ms = ms.max(1.0);
    let step = 10.0_f64.powf((ms / 5.0).log10().floor());
    (ms / step).ceil() * step
}

impl IntoElement for TraceWaterfall {
    fn into_element(self) -> Element {
        let Self { props, selection } = self;
        component(move || {
            let c = use_chatcn();
            let selection = use_model(selection);
            let default_depth = gui::untrack(|| crate::read(&props).default_depth);
            let depth = Signal::new(default_depth);
            let mut depth_options = vec![("1", Some(1)), ("2", Some(2)), ("All", None)];
            if let Some(depth) = default_depth.filter(|depth| !matches!(*depth, 1 | 2)) {
                depth_options.push(("Default", Some(depth)));
            }
            let data = Computed::new(move || crate::read(&props));
            let spans = Computed::new(move || data.with(|p| latest_spans(&p.spans)));
            let tree = Computed::new(move || spans.with(|spans| span_rows(spans)));
            let changes = Signal::new(HashMap::<String, bool>::new());
            let focus = Signal::new(None::<String>);
            let hovered = Signal::new(None::<(f64, f64)>);
            let list = ListState::new(32.0);
            let viewport_focus = FocusHandle::new();
            let shown =
                Computed::new(move || tree.with(|rows| changes.with(|changes| visible(rows, depth.get(), changes))));
            let ids =
                Computed::new(move || tree.with(|rows| rows.iter().map(|row| row.id.clone()).collect::<HashSet<_>>()));
            let _prune = gui::watch(
                move || ids.get(),
                move |ids, _| {
                    changes.update(|changes| changes.retain(|id, _| ids.contains(id)));
                    if focus.get_untracked().is_some_and(|id| !ids.contains(&id)) {
                        focus.set(None);
                    }
                },
            );
            let row_at = move |index: u64| {
                let index = usize::try_from(index).ok()?;
                let tree_index = shown.with(|shown| shown.get(index).copied())?;
                tree.with(|tree| tree.get(tree_index).cloned())
            };
            let active_index = move || {
                let focus = focus.get();
                shown
                    .with(|shown| {
                        tree.with(|tree| {
                            focus.and_then(|id| {
                                shown
                                    .iter()
                                    .position(|index| tree.get(*index).is_some_and(|row| row.id == id))
                            })
                        })
                    })
                    .unwrap_or_default()
            };
            let open = move |item: &SpanRow| {
                changes
                    .with(|changes| changes.get(&item.id).copied())
                    .unwrap_or_else(|| depth.get().is_none_or(|depth| item.depth.saturating_add(1) < depth))
            };
            let toggle = move |item: &SpanRow| {
                let expanded = gui::untrack(|| open(item));
                changes.update(|changes| {
                    changes.insert(item.id.clone(), !expanded);
                });
            };
            let elapsed = crate::hooks::use_elapsed(move || data.with(|p| p.live));
            let mounted_at = gui::clock::current_time();
            let live_base = Signal::new(mounted_at);
            let sampled_now = Signal::new(mounted_at);
            let _sample = gui::watch(
                move || elapsed.seconds(),
                move |_, _| sampled_now.set(gui::clock::current_time()),
            );
            let _restart = gui::watch(
                move || data.with(|p| p.live),
                move |live, _| {
                    if *live {
                        let at = gui::clock::current_time();
                        live_base.set(at);
                        sampled_now.set(at);
                    }
                },
            );
            let now = Computed::new(move || {
                data.with(|p| {
                    p.live.then(|| {
                        let from = p.started_at.unwrap_or_else(|| live_base.get());
                        sampled_now.get().saturating_sub(from).as_secs_f64() * 1_000.0
                    })
                })
            });
            let recorded_end = Computed::new(move || {
                spans.with(|items| items.iter().fold(0.0_f64, |end, span| end.max(span.end_ms(None))))
            });
            let end = Computed::new(move || timeline_end(recorded_end.get().max(now.get().unwrap_or_default())));
            let count = move || {
                if data.with(|p| p.loading) {
                    0
                } else {
                    u64::try_from(shown.with(Vec::len)).unwrap_or(u64::MAX)
                }
            };
            let handle_key = move |key: &Key| {
                gui::untrack(|| {
                    let count = count();
                    if count == 0 {
                        return false;
                    }
                    let index = u64::try_from(active_index()).unwrap_or_default();
                    let Some(item) = row_at(index) else { return false };
                    let next = match key {
                        Key::Named(NamedKey::ArrowDown) => index.saturating_add(1).min(count.saturating_sub(1)),
                        Key::Named(NamedKey::ArrowUp) => index.saturating_sub(1),
                        Key::Named(NamedKey::Home) => 0,
                        Key::Named(NamedKey::End) => count.saturating_sub(1),
                        Key::Named(NamedKey::ArrowRight) if item.has_children => {
                            if !open(&item) {
                                toggle(&item);
                                return true;
                            }
                            index.saturating_add(1)
                        }
                        Key::Named(NamedKey::ArrowLeft) if item.has_children && open(&item) => {
                            toggle(&item);
                            return true;
                        }
                        Key::Named(NamedKey::ArrowLeft) => match item.parent.as_ref().and_then(|id| {
                            shown.with(|shown| {
                                tree.with(|tree| {
                                    shown
                                        .iter()
                                        .position(|index| tree.get(*index).is_some_and(|row| &row.id == id))
                                })
                            })
                        }) {
                            Some(index) => u64::try_from(index).unwrap_or_default(),
                            None => return false,
                        },
                        Key::Named(NamedKey::Enter | NamedKey::Space) => {
                            selection.set(Some(item.id));
                            return true;
                        }
                        _ => return false,
                    };
                    if let Some(item) = row_at(next) {
                        focus.set(Some(item.id));
                        list.scroll_into_view(next);
                    }
                    true
                })
            };
            let layout = virtual_each_in(
                &list,
                count,
                move |index| row_at(index).map_or(index, |row| key_of(&row.id)),
                move |item| {
                    let row_data = move || row_at(item.index()).unwrap_or_default();
                    let span = move || spans.with(|spans| spans.get(row_data().index).cloned().unwrap_or_default());
                    let duration = move || {
                        let span = span();
                        (span.end_ms(now.get()) - span.start_ms).max(0.0)
                    };
                    let label = move || {
                        let span = span();
                        format!(
                            "{} · {} · {} · {} to {}",
                            span.name,
                            span.kind.label(),
                            span.status.label(),
                            format_span_ms(span.start_ms),
                            format_span_ms(span.end_ms(now.get()))
                        )
                    };
                    row(8.0)
                        .named("trace-waterfall-row")
                        .role(Role::Row)
                        .height(32.0)
                        .aria_level(move || row_data().depth.saturating_add(1))
                        .aria_pos_in_set(move || row_data().position, move || row_data().siblings)
                        .aria_expanded(move || {
                            let row = row_data();
                            row.has_children.then(|| open(&row))
                        })
                        .aria_selected(move || {
                            Some(
                                selection
                                    .with(|id| id.as_deref() == Some(row_data().id.as_str()))
                                    .unwrap_or_default(),
                            )
                        })
                        .aria_label(move || Some(label()))
                        .padding_x(8.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .background(move || {
                            let id = row_data().id;
                            let active = focus.with(|focus| focus.as_deref() == Some(id.as_str()))
                                || selection
                                    .with(|selected| selected.as_deref() == Some(id.as_str()))
                                    .unwrap_or_default();
                            active.then(|| c.get().fill)
                        })
                        .on_click(move |_| {
                            let id = gui::untrack(row_data).id;
                            focus.set(Some(id.clone()));
                            viewport_focus.focus();
                            selection.set(Some(id));
                        })
                        .on_hover(move |inside| {
                            if inside {
                                let span = gui::untrack(span);
                                hovered.set(Some((span.start_ms, span.end_ms(gui::untrack(|| now.get())))));
                            } else {
                                hovered.set(None);
                            }
                        })
                        .child(
                            row(4.0)
                                .width(pct(34.0))
                                .min_width(0.0)
                                .padding_left(move || fl(row_data().depth.min(12)) * 10.0)
                                .child(show(
                                    move || row_data().has_children,
                                    move || {
                                        div()
                                            .named("trace-waterfall-disclose")
                                            .size(18.0)
                                            .aria_hidden(true)
                                            .on_click(move |_| toggle(&gui::untrack(row_data)))
                                            .child(dynamic_view(
                                                move || open(&row_data()),
                                                |open| {
                                                    icon(if *open { Icon::ChevronDown } else { Icon::ChevronRight })
                                                        .size(14.0)
                                                },
                                            ))
                                    },
                                ))
                                .child(dynamic_view(move || span().kind, |kind| icon(kind.glyph())))
                                .child(text_bound(move || span().name).truncate(true)),
                        )
                        .child(
                            div()
                                .position(Position::Relative)
                                .flex_grow(1.0)
                                .height(21.0)
                                .children((1..4_u16).map(|tick| {
                                    div()
                                        .position(Position::Absolute)
                                        .top(0.0)
                                        .bottom(0.0)
                                        .width(1.0)
                                        .left(pct(f32::from(tick) * 25.0))
                                        .background(move || c.get().border.opacity(0.45))
                                        .aria_hidden(true)
                                        .pass_through()
                                }))
                                .child(
                                    div()
                                        .position(Position::Absolute)
                                        .top(0.0)
                                        .bottom(0.0)
                                        .left(move || {
                                            pct(narrow(hovered.get().map_or(0.0, |(from, _)| from / end.get()) * 100.0))
                                        })
                                        .width(move || {
                                            pct(narrow(
                                                hovered
                                                    .get()
                                                    .map_or(0.0, |(from, to)| (to - from).max(0.0) / end.get())
                                                    * 100.0,
                                            ))
                                        })
                                        .background(move || c.get().fill),
                                )
                                .child(
                                    div()
                                        .named("trace-waterfall-bar")
                                        .position(Position::Absolute)
                                        .top(5.0)
                                        .height(11.0)
                                        .min_width(1.0)
                                        .radius(3.0)
                                        .left(move || {
                                            pct(narrow((span().start_ms / end.get()).clamp(0.0, 1.0) * 100.0))
                                        })
                                        .width(move || pct(narrow((duration() / end.get()).clamp(0.0, 1.0) * 100.0)))
                                        .background(move || match span().status {
                                            SpanStatus::Error => c.get().status.red.fg,
                                            SpanStatus::Running => c.get().status.blue.fg,
                                            SpanStatus::Ok => c.get().primary.opacity(span().kind.weight()),
                                        }),
                                )
                                .child(show(
                                    move || now.with(Option::is_some),
                                    move || {
                                        div()
                                            .position(Position::Absolute)
                                            .top(0.0)
                                            .bottom(0.0)
                                            .width(1.0)
                                            .left(move || {
                                                pct(narrow(
                                                    (now.get().unwrap_or_default() / end.get()).clamp(0.0, 1.0) * 100.0,
                                                ))
                                            })
                                            .background(move || c.get().status.blue.fg)
                                    },
                                )),
                        )
                        .child(text_bound(move || format_span_ms(duration())).width(64.0))
                        .child(show(
                            move || data.with(|p| p.columns.tokens),
                            move || {
                                text_bound(move || row_data().tokens.map_or_else(|| "—".to_owned(), format_count))
                                    .width(60.0)
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.columns.cost),
                            move || {
                                text_bound(move || row_data().cost.map_or_else(|| "—".to_owned(), format_usd))
                                    .width(76.0)
                            },
                        ))
                },
                |viewport| {
                    viewport
                        .named("trace-waterfall-scroll")
                        .track_focus(viewport_focus)
                        .tab_stop(move || count() > 0)
                        .on_key_down(move |event| handle_key(&event.key))
                },
            )
            .height(move || data.with(|p| p.max_height).max(32.0));
            panel(c, "trace-waterfall")
                .role(Role::TreeGrid)
                .aria_row_count(move || usize::try_from(count()).unwrap_or(usize::MAX))
                .aria_label(move || Some(data.with(|p| p.labels.title.clone())))
                .child(
                    row(12.0)
                        .padding(10.0)
                        .child(text_bound(move || data.with(|p| p.labels.title.clone())).font_weight(600))
                        .child(text_bound(move || data.with(|p| p.meta.clone())))
                        .child(
                            text_bound(move || {
                                format!("{} spans · {}", shown.with(Vec::len), format_span_ms(end.get()))
                            })
                            .flex_grow(1.0),
                        )
                        .child(segmented(
                            c,
                            "trace-waterfall-depth",
                            "Visible nesting depth",
                            depth_options,
                            move || depth.get(),
                            move |choice| {
                                gui::batch(|| {
                                    changes.set(HashMap::new());
                                    depth.set(choice);
                                })
                            },
                        )),
                )
                .child(show(
                    move || !data.with(|p| p.loading) && count() > 0,
                    move || {
                        row(8.0)
                            .padding_x(8.0)
                            .role(Role::Row)
                            .child(
                                text_bound(move || data.with(|p| p.labels.span.clone()))
                                    .width(pct(34.0))
                                    .role(Role::ColumnHeader),
                            )
                            .child(
                                row(0.0)
                                    .flex_grow(1.0)
                                    .justify_content(Justify::Between)
                                    .children((0..=4_u16).map(|tick| {
                                        text_bound(move || format_span_ms(end.get() * f64::from(tick) / 4.0))
                                            .text_size(11.0)
                                            .text_color(move || c.get().fg_muted)
                                    })),
                            )
                            .child(
                                text_bound(move || data.with(|p| p.labels.duration.clone()))
                                    .width(64.0)
                                    .role(Role::ColumnHeader),
                            )
                            .child(show(
                                move || data.with(|p| p.columns.tokens),
                                move || {
                                    text_bound(move || data.with(|p| p.labels.tokens.clone()))
                                        .width(60.0)
                                        .role(Role::ColumnHeader)
                                },
                            ))
                            .child(show(
                                move || data.with(|p| p.columns.cost),
                                move || {
                                    text_bound(move || data.with(|p| p.labels.cost.clone()))
                                        .width(76.0)
                                        .role(Role::ColumnHeader)
                                },
                            ))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.loading),
                    move || {
                        row(8.0)
                            .padding(10.0)
                            .child(shadcn::skeleton().height(16.0).width(64.0))
                            .child(text_bound(move || data.with(|p| p.labels.loading.clone())))
                    },
                ))
                .child(show(
                    move || !data.with(|p| p.loading) && spans.with(Vec::is_empty),
                    move || text_bound(move || data.with(|p| p.labels.empty.clone())).padding(10.0),
                ))
                .child(layout)
        })
        .into_element()
    }
}
