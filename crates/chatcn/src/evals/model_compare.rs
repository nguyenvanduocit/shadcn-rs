//! Model compare: one prompt across any number of models. Each column shows time to first token, latency, output
//! tokens and cost against a baseline ("+340 ms", "2.1×", "25% less"), and the best latency, length and cost among
//! finished columns are marked in words. Differences are neutral on purpose: nothing turns green or red. Answers
//! scroll together while Sync scroll is on.
//!
//! A column is an article named for its model; its answer is a focusable scroll region. The summary of fastest,
//! shortest and cheapest is a polite live region heard once every run has finished.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, Role, ScrollHandle, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::content::{MarkdownProps, markdown};
use crate::data::parts::{group_number, now, px32};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a column's run is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CompareStatus {
    /// Not started.
    Pending,
    /// Text is arriving.
    Streaming,
    /// Finished.
    #[default]
    Done,
    /// Failed.
    Error,
}

/// One model's run.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CompareColumn {
    /// Stable id.
    pub id: String,
    /// The model's name.
    pub model: String,
    /// A line under it, such as the provider.
    pub detail: Option<String>,
    /// Where the run is.
    pub status: CompareStatus,
    /// The answer so far.
    pub text: String,
    /// Time to first token.
    pub ttft_ms: Option<f64>,
    /// Total time.
    pub duration_ms: Option<f64>,
    /// Prompt tokens.
    pub input_tokens: Option<u64>,
    /// Answer tokens.
    pub output_tokens: Option<u64>,
    /// Cost in US dollars.
    pub cost_usd: Option<f64>,
    /// Why it failed.
    pub error: Option<String>,
}

impl CompareColumn {
    /// `model` under `id`.
    #[must_use]
    pub fn new(id: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            model: model.into(),
            ..Self::default()
        }
    }
    setters!(
        detail: Option<String>,
        status: CompareStatus,
        text: String,
        ttft_ms: Option<f64>,
        duration_ms: Option<f64>,
        input_tokens: Option<u64>,
        output_tokens: Option<u64>,
        cost_usd: Option<f64>,
        error: Option<String>,
    );
}

/// A model compare's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ModelCompareProps {
    /// The runs.
    pub columns: Vec<CompareColumn>,
    /// Shown above the columns.
    pub prompt: Option<String>,
    /// The baseline, controlled.
    pub baseline_id: Option<String>,
    /// The first baseline; default the first column.
    pub default_baseline_id: Option<String>,
    /// Told each baseline pick.
    pub on_baseline_change: Option<Callback<String>>,
    /// Controlled Sync scroll.
    pub sync_scroll: Option<bool>,
    /// Default on.
    pub default_sync_scroll: bool,
    /// Adds Retry on failures.
    pub on_retry: Option<Callback<String>>,
    /// Adds Remove to each column.
    pub on_remove: Option<Callback<String>>,
    /// Default 320.
    pub body_height: f32,
}

impl Default for ModelCompareProps {
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            prompt: None,
            baseline_id: None,
            default_baseline_id: None,
            on_baseline_change: None,
            sync_scroll: None,
            default_sync_scroll: true,
            on_retry: None,
            on_remove: None,
            body_height: 320.0,
        }
    }
}

impl ModelCompareProps {
    /// A compare of `columns`.
    #[must_use]
    pub fn new(columns: Vec<CompareColumn>) -> Self {
        Self {
            columns,
            ..Self::default()
        }
    }
    setters!(
        prompt: Option<String>,
        baseline_id: Option<String>,
        default_baseline_id: Option<String>,
        sync_scroll: Option<bool>,
        default_sync_scroll: bool,
        body_height: f32,
    );

    /// Tell `f` each baseline pick.
    #[must_use]
    pub fn on_baseline_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_baseline_change = Some(Callback::new(f));
        self
    }

    /// Offer Retry on failures.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }

    /// Offer Remove on each column.
    #[must_use]
    pub fn on_remove(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_remove = Some(Callback::new(f));
        self
    }
}

/// A metric a column is measured by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Metric {
    Ttft,
    Latency,
    Output,
    Cost,
}

impl Metric {
    const ALL: [Self; 4] = [Self::Ttft, Self::Latency, Self::Output, Self::Cost];

    fn of(self, c: &CompareColumn) -> Option<f64> {
        match self {
            Self::Ttft => c.ttft_ms,
            Self::Latency => c.duration_ms,
            Self::Output => c.output_tokens.map(super::context_window_map::fl64),
            Self::Cost => c.cost_usd,
        }
        .filter(|v| v.is_finite() && *v >= 0.0)
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Ttft => "First token",
            Self::Latency => "Latency",
            Self::Output => "Output",
            Self::Cost => "Cost",
        }
    }

    /// The word for the best column; time to first token gets none.
    const fn best(self) -> Option<&'static str> {
        match self {
            Self::Ttft => None,
            Self::Latency => Some("Fastest"),
            Self::Output => Some("Shortest"),
            Self::Cost => Some("Cheapest"),
        }
    }

    fn show(self, v: f64) -> String {
        match self {
            Self::Ttft | Self::Latency => ms(v),
            Self::Output => format!("{} tokens", group_number(v, 0)),
            Self::Cost => usd(v),
        }
    }
}

fn ms(v: f64) -> String {
    if v >= 1000.0 {
        format!("{:.1} s", v / 1000.0)
    } else {
        format!("{v:.0} ms")
    }
}

fn usd(v: f64) -> String {
    if v < 0.01 {
        format!("${v:.4}")
    } else {
        format!("${v:.3}")
    }
}

/// A column's difference from the baseline in neutral words.
fn difference(m: Metric, v: f64, base: f64) -> String {
    match m {
        Metric::Ttft | Metric::Latency => {
            let d = v - base;
            if d.abs() < 0.5 {
                "Same".to_owned()
            } else if d > 0.0 {
                format!("+{d:.0} ms")
            } else {
                format!("−{:.0} ms", -d)
            }
        }
        Metric::Output => {
            if base <= 0.0 {
                String::new()
            } else {
                format!("{:.1}×", v / base)
            }
        }
        Metric::Cost => {
            if base <= 0.0 {
                return String::new();
            }
            let r = (v - base) / base * 100.0;
            if r.abs() < 0.5 {
                "Same".to_owned()
            } else if r < 0.0 {
                format!("{:.0}% less", -r)
            } else {
                format!("{r:.0}% more")
            }
        }
    }
}

/// The id of the best finished column on `m`, lowest first, when at least two finished columns have it.
fn best_of(cols: &[CompareColumn], m: Metric) -> Option<String> {
    let done: Vec<(&CompareColumn, f64)> = cols
        .iter()
        .filter(|c| c.status == CompareStatus::Done)
        .filter_map(|c| m.of(c).map(|v| (c, v)))
        .collect();
    if done.len() < 2 {
        return None;
    }
    done.iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _)| c.id.clone())
}

/// A model compare.
#[must_use]
pub fn model_compare<M>(props: impl IntoValue<ModelCompareProps, M>) -> Element {
    let source: Value<ModelCompareProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let local_base: Signal<Option<String>> =
            Signal::new(gui::untracked(|| data.with(|p| p.default_baseline_id.clone())));
        let baseline = Computed::new(move || {
            data.with(|p| {
                p.baseline_id
                    .clone()
                    .or_else(|| local_base.get())
                    .filter(|b| p.columns.iter().any(|c| c.id == *b))
                    .or_else(|| p.columns.first().map(|c| c.id.clone()))
            })
        });
        let local_sync = Signal::new(gui::untracked(|| data.with(|p| p.default_sync_scroll)));
        let sync = Computed::new(move || data.with(|p| p.sync_scroll).unwrap_or_else(|| local_sync.get()));
        // One scroll handle per column id, kept for the element's life.
        let handles: Signal<Vec<(String, ScrollHandle)>> = Signal::new(Vec::new());
        let s1 = source.clone();
        let set_base = move |id: String| {
            let p = now(&s1);
            if p.baseline_id.is_none() {
                local_base.set(Some(id.clone()));
            }
            if let Some(f) = p.on_baseline_change {
                let _ = f.call(id);
            }
        };
        let s2 = source;
        let toggle_sync = move || {
            if now(&s2).sync_scroll.is_none() {
                local_sync.set(!local_sync.get_untracked());
            }
        };
        let summary = Computed::new(move || {
            data.with(|p| {
                let cols = &p.columns;
                if cols.is_empty()
                    || cols
                        .iter()
                        .any(|c| matches!(c.status, CompareStatus::Pending | CompareStatus::Streaming))
                {
                    return String::new();
                }
                let name =
                    |id: Option<String>| id.and_then(|id| cols.iter().find(|c| c.id == id).map(|c| c.model.clone()));
                let mut parts = Vec::new();
                for m in [Metric::Latency, Metric::Output, Metric::Cost] {
                    if let (Some(word), Some(n)) = (m.best(), name(best_of(cols, m))) {
                        parts.push(format!("{word}: {n}"));
                    }
                }
                if parts.is_empty() {
                    String::new()
                } else {
                    format!("{}.", parts.join(". "))
                }
            })
        });
        div()
            .named("model-compare")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(show(
                move || data.with(|p| p.prompt.is_some()),
                move || {
                    div()
                        .padding(12.0)
                        .radius(move || c.get().radius.md)
                        .background(move || c.get().inset)
                        .child(
                            text_bound(move || data.with(|p| p.prompt.clone().unwrap_or_default()))
                                .named("model-compare-prompt")
                                .text_size(13.0)
                                .text_color(move || c.get().fg),
                        )
                },
            ))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .child(
                        text_bound(move || summary.get())
                            .named("model-compare-summary")
                            .role(Role::Status)
                            .aria_live(gui::Live::Polite)
                            .flex_grow(1.0)
                            .text_size(12.5)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("model-compare-sync")
                            .child(text("Sync scroll"))
                            .on_click(move |_| toggle_sync())
                            .into_div()
                            .aria_pressed(move || Some(sync.get())),
                    ),
            )
            .child(
                show(
                    move || data.with(|p| p.columns.is_empty()),
                    move || {
                        text("Add a model to compare.")
                            .named("model-compare-empty")
                            .padding(16.0)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                    },
                )
                .or_else(move || {
                    let set_base = set_base.clone();
                    div()
                        .named("model-compare-columns")
                        .display(Display::Flex)
                        .gap(10.0)
                        .overflow_x(Overflow::Scroll)
                        .child(each(
                            move || data.with(|p| p.columns.iter().map(|c| c.id.clone()).collect::<Vec<_>>()),
                            Clone::clone,
                            move |row| column(c, data, baseline, sync, handles, row.key(), set_base.clone()),
                        ))
                })
                .into_element(),
            )
            .into_element()
    })
    .into_element()
}

fn handle_for(handles: Signal<Vec<(String, ScrollHandle)>>, sync: Computed<bool>, id: &str) -> ScrollHandle {
    // A column's handle lives with its row. It joins the shared list at its first layout (a render must not write
    // live state); a removed column's dead handle is dropped then.
    let me = ScrollHandle::new();
    let keep = me;
    let id = id.to_owned();
    let joined = Signal::new(false);
    let last_wheel = Signal::new(0);
    me.on_layout(move |_| {
        if !joined.get_untracked() {
            joined.set(true);
            let id = id.clone();
            handles.update(move |v| {
                v.retain(|(k, old)| *k != id && old.is_alive());
                v.push((id, keep));
            });
        }
        // The reader's wheel on this answer moves the others while Sync scroll is on.
        let wheels = me.wheels();
        let wheeled = wheels != last_wheel.get_untracked();
        if wheeled {
            last_wheel.set(wheels);
        }
        if !wheeled || !sync.get_untracked() {
            return false;
        }
        let at = me.offset();
        let mut moved = false;
        handles.with_untracked(|v| {
            for (k, h) in v {
                if *k != id && h.is_alive() && (h.offset().1 - at.1).abs() > 0.5 {
                    h.scroll_to((h.offset().0, at.1));
                    moved = true;
                }
            }
        });
        moved
    });
    me
}

#[expect(
    clippy::too_many_lines,
    reason = "one column: header, metrics and answer read top to bottom"
)]
fn column(
    c: ChatcnHandle,
    data: Computed<ModelCompareProps>,
    baseline: Computed<Option<String>>,
    sync: Computed<bool>,
    handles: Signal<Vec<(String, ScrollHandle)>>,
    id: String,
    set_base: impl Fn(String) + Clone + 'static,
) -> Div {
    let col = {
        let id = id.clone();
        Computed::new(move || {
            data.with(|p| p.columns.iter().find(|c| c.id == id).cloned())
                .unwrap_or_default()
        })
    };
    let is_base = {
        let id = id.clone();
        move || baseline.get().as_deref() == Some(id.as_str())
    };
    let scroll = handle_for(handles, sync, &id);
    let ib = is_base.clone();
    let ib2 = is_base.clone();
    let id_base = id.clone();
    let id_retry = id.clone();
    let id_remove = id;
    div()
        .named("model-compare-column")
        .role(Role::Article)
        .aria_label(move || Some(col.with(|c| c.model.clone())))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(240.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || if ib() { c.get().border_strong } else { c.get().border })
        .background(move || c.get().card)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .padding_x(12.0)
                .padding_y(10.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    div()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .child(
                            text_bound(move || col.with(|c| c.model.clone()))
                                .named("model-compare-model")
                                .line_clamp(1)
                                .text_size(13.0)
                                .font_weight(500)
                                .text_color(move || c.get().fg),
                        )
                        .child(
                            text_bound(move || {
                                let base = if ib2() { "Baseline" } else { "" };
                                let detail = col.with(|c| c.detail.clone()).unwrap_or_default();
                                match (base.is_empty(), detail.is_empty()) {
                                    (true, _) => detail,
                                    (false, true) => base.to_owned(),
                                    (false, false) => format!("{base} · {detail}"),
                                }
                            })
                            .named("model-compare-detail")
                            .text_size(11.5)
                            .text_color(move || c.get().fg_subtle),
                        ),
                )
                .child(show(
                    move || !is_base(),
                    move || {
                        let set_base = set_base.clone();
                        let id = id_base.clone();
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("model-compare-baseline")
                            .aria_label(move || Some(format!("Use {} as baseline", col.with(|c| c.model.clone()))))
                            .child(text("Baseline"))
                            .on_click(move |_| set_base(id.clone()))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.on_remove.is_some()),
                    move || {
                        let id = id_remove.clone();
                        button(ButtonVariant::Ghost, ButtonSize::IconSm)
                            .named("model-compare-remove")
                            .aria_label(move || Some(format!("Remove {}", col.with(|c| c.model.clone()))))
                            .child(icon(Icon::X).aria_hidden(true))
                            .on_click(move |_| {
                                if let Some(f) = data.with_untracked(|p| p.on_remove.clone()) {
                                    let _ = f.call(id.clone());
                                }
                            })
                    },
                )),
        )
        .child(metrics(c, data, baseline, col))
        .child(
            show(
                move || col.with(|c| c.status) == CompareStatus::Error,
                move || {
                    let id = id_retry.clone();
                    div()
                        .named("model-compare-error")
                        .role(Role::Alert)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .padding(12.0)
                        .child(
                            text_bound(move || {
                                col.with(|c| c.error.clone().unwrap_or_else(|| "The run failed.".to_owned()))
                            })
                            .text_size(12.5)
                            .text_color(move || c.get().status.red.fg),
                        )
                        .child(show(
                            move || data.with(|p| p.on_retry.is_some()),
                            move || {
                                let id = id.clone();
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("model-compare-retry")
                                    .child(icon(Icon::RotateCcw).aria_hidden(true))
                                    .child(text("Retry"))
                                    .on_click(move |_| {
                                        if let Some(f) = data.with_untracked(|p| p.on_retry.clone()) {
                                            let _ = f.call(id.clone());
                                        }
                                    })
                            },
                        ))
                },
            )
            .or_else(move || {
                div()
                    .named("model-compare-answer")
                    .role(Role::Region)
                    .aria_label(move || Some(format!("Answer from {}", col.with(|c| c.model.clone()))))
                    .focusable()
                    .track_scroll(&scroll)
                    .height(move || data.with(|p| p.body_height))
                    .overflow_y(Overflow::Scroll)
                    .padding(12.0)
                    .child(
                        show(
                            move || col.with(|c| c.status == CompareStatus::Pending && c.text.is_empty()),
                            move || {
                                text("Waiting to start…")
                                    .text_size(12.5)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        )
                        .or_else(move || {
                            markdown(
                                MarkdownProps::default()
                                    .text(move || col.with(|c| c.text.clone()))
                                    .streaming(move || col.with(|c| c.status) == CompareStatus::Streaming),
                            )
                        }),
                    )
            })
            .into_element(),
        )
}

fn metrics(
    c: ChatcnHandle,
    data: Computed<ModelCompareProps>,
    baseline: Computed<Option<String>>,
    col: Computed<CompareColumn>,
) -> Div {
    let mut d = div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .padding_x(12.0)
        .padding_y(10.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border);
    for m in Metric::ALL {
        let value = Computed::new(move || col.with(|c| m.of(c)));
        let base = Computed::new(move || {
            let b = baseline.get();
            data.with(|p| {
                p.columns
                    .iter()
                    .find(|c| Some(&c.id) == b.as_ref())
                    .and_then(|c| m.of(c))
            })
        });
        let most =
            Computed::new(move || data.with(|p| p.columns.iter().filter_map(|c| m.of(c)).fold(0.0_f64, f64::max)));
        let best = Computed::new(move || {
            m.best().is_some() && data.with(|p| best_of(&p.columns, m)) == Some(col.with(|c| c.id.clone()))
        });
        let is_base = move || baseline.get() == Some(col.with(|c| c.id.clone()));
        let words = move || {
            let Some(v) = value.get() else {
                return "—".to_owned();
            };
            let mut s = m.show(v);
            if let Some(b) = base.get()
                && !is_base()
            {
                let diff = difference(m, v, b);
                if !diff.is_empty() {
                    s.push_str(&format!(", {diff}"));
                }
            }
            if best.get()
                && let Some(w) = m.best()
            {
                s.push_str(&format!(", {w}"));
            }
            s
        };
        d = d.child(
            div()
                .named("model-compare-metric")
                .aria_label(move || Some(format!("{}: {}", m.label(), words())))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(3.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(6.0)
                        .child(
                            text(m.label())
                                .flex_grow(1.0)
                                .text_size(11.5)
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(
                            text_bound(words)
                                .text_size(12.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg),
                        ),
                )
                .child(
                    div()
                        .aria_hidden(true)
                        .height(4.0)
                        .radius(2.0)
                        .background(move || c.get().fill)
                        .child(
                            div()
                                .height(4.0)
                                .radius(2.0)
                                .width(move || {
                                    let share = match (value.get(), most.get()) {
                                        (Some(v), m) if m > 0.0 => v / m,
                                        _ => 0.0,
                                    };
                                    pct(px32(share * 100.0))
                                })
                                .background(move || c.get().fg_muted)
                                .transition(Properties::WIDTH)
                                .duration_ms(300.0),
                        ),
                ),
        );
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differences_are_neutral_words_and_best_needs_two_finished() {
        assert_eq!(difference(Metric::Latency, 1340.0, 1000.0), "+340 ms");
        assert_eq!(difference(Metric::Latency, 880.0, 1000.0), "−120 ms");
        assert_eq!(difference(Metric::Output, 420.0, 200.0), "2.1×");
        assert_eq!(difference(Metric::Cost, 0.0075, 0.01), "25% less");
        let a = CompareColumn::new("a", "A").duration_ms(Some(900.0));
        let b = CompareColumn::new("b", "B").duration_ms(Some(700.0));
        let s = CompareColumn::new("s", "S")
            .duration_ms(Some(100.0))
            .status(CompareStatus::Streaming);
        assert_eq!(best_of(&[a.clone(), b, s], Metric::Latency), Some("b".to_owned()));
        assert_eq!(best_of(&[a], Metric::Latency), None);
    }
}
