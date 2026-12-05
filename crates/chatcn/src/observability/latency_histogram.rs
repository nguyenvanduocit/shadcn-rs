//! Latency histogram: how long requests took, in bins, with p50, p90 and p99 as pills over the plot and as text
//! above it. The scale ends just past the 99.5th percentile (or at `max_ms`), so one outlier never flattens the
//! plot; slower requests land in the last bin. With a `target`, the zone past it is shaded and the share over it is
//! stated; without one, bins past p90 take a second hue. Point at a bin for its range, its count and how many
//! requests were at least that fast; pick it to list its requests, slowest first. `Compact` is a one line strip
//! with p50 and p99 for table rows; rows given the same `max_ms` share an axis.
//!
//! Each bin is a toggle button named by its range and count; the arrows, Home and End move between bins. Nothing
//! moves.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, FocusHandle, Key, NamedKey, Role, Signal, Toggled, div, text, text_bound};

use crate::agents::parts::Latest;
use crate::agents::{format_count, format_latency};
use crate::observability::parts::{col, fd, floor_count, narrow, quiet, round_count, row};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One request.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct LatencySample {
    /// Its id.
    pub id: String,
    /// How long it took.
    pub ms: f64,
    /// What it was (a route, a prompt).
    pub label: Option<String>,
}

impl LatencySample {
    /// Request `id` that took `ms`.
    #[must_use]
    pub fn new(id: impl Into<String>, ms: f64) -> Self {
        Self {
            id: id.into(),
            ms,
            label: None,
        }
    }

    /// What it was.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// The plot or one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum LatencyVariant {
    /// The plot with its percentiles and drill down.
    #[default]
    Default,
    /// A one line strip for a table row.
    Compact,
}

/// What a latency histogram shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LatencyHistogramProps {
    /// One per request.
    pub samples: Vec<LatencySample>,
    /// The latency target, ms: shades the zone past it.
    pub target: Option<f64>,
    /// Plot or line.
    pub variant: LatencyVariant,
    /// Where the scale ends, to line up compact rows.
    pub max_ms: Option<f64>,
    /// How many bins. Default 20.
    pub bins: usize,
    /// The plot's height. Default 160.
    pub height: f32,
    /// Makes listed requests buttons.
    pub on_open: Option<Callback<String>>,
}

impl Default for LatencyHistogramProps {
    fn default() -> Self {
        Self {
            samples: Vec::new(),
            target: None,
            variant: LatencyVariant::Default,
            max_ms: None,
            bins: 20,
            height: 160.0,
            on_open: None,
        }
    }
}

impl LatencyHistogramProps {
    setters!(
        samples: Vec<LatencySample>,
        target: Option<f64>,
        variant: LatencyVariant,
        max_ms: Option<f64>,
        bins: usize,
        height: f32,
    );

    /// A histogram of `samples`.
    #[must_use]
    pub fn new(samples: Vec<LatencySample>) -> Self {
        Self {
            samples,
            ..Self::default()
        }
    }

    /// Makes listed requests buttons that call `f` with the request's id.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }

    fn sorted(&self) -> Vec<f64> {
        let mut v: Vec<f64> = self
            .samples
            .iter()
            .map(|s| s.ms)
            .filter(|m| m.is_finite())
            .map(|m| m.max(0.0))
            .collect();
        v.sort_by(f64::total_cmp);
        v
    }

    /// The `q`-th quantile (0 to 1) by nearest rank, `None` without samples.
    #[must_use]
    pub fn percentile(&self, q: f64) -> Option<f64> {
        quantile(&self.sorted(), q)
    }

    /// Where the scale ends.
    #[must_use]
    pub fn scale_max(&self) -> f64 {
        if let Some(m) = self.max_ms.filter(|m| m.is_finite() && *m > 0.0) {
            return m;
        }
        let sorted = self.sorted();
        let p995 = quantile(&sorted, 0.995).unwrap_or(1.0);
        // Nearest rank can select the slowest request on short samples.
        let second_slowest = sorted.get(sorted.len().saturating_sub(2)).copied().unwrap_or(p995);
        let top = p995.min(second_slowest).max(self.target.unwrap_or(0.0));
        // Just past it, at a round step, so the axis reads.
        nice_ceil(top * 1.02).max(1.0)
    }

    fn bin_count(&self) -> usize {
        self.bins.clamp(1, 200)
    }

    /// The bin a time lands in: past the scale, the last.
    fn bin_of(&self, ms: f64, max: f64) -> usize {
        let n = self.bin_count();
        floor_count(ms / max * fd(n)).min(n.saturating_sub(1))
    }

    /// Requests per bin.
    #[must_use]
    pub fn counts(&self) -> Vec<usize> {
        let max = self.scale_max();
        let mut out = vec![0_usize; self.bin_count()];
        for s in &self.samples {
            if s.ms.is_finite()
                && let Some(c) = out.get_mut(self.bin_of(s.ms.max(0.0), max))
            {
                *c = c.saturating_add(1);
            }
        }
        out
    }

    /// The range of bin `i`, ms.
    fn range(&self, i: usize) -> (f64, f64) {
        let w = self.scale_max() / fd(self.bin_count());
        (w * fd(i), w * fd(i.saturating_add(1)))
    }

    /// The share of requests over the target.
    #[must_use]
    pub fn over_target(&self) -> Option<f64> {
        let t = self.target?;
        let n = self.samples.len();
        (n > 0).then(|| fd(self.samples.iter().filter(|s| s.ms > t).count()) / fd(n))
    }

    /// Bin `i` in words: "1.2 s to 1.5 s, 48 requests".
    fn describe(&self, i: usize, count: usize) -> String {
        let (a, b) = self.range(i);
        let last = i.saturating_add(1) == self.bin_count();
        let range = if last {
            format!("{} and slower", latency(a))
        } else {
            format!("{} to {}", latency(a), latency(b))
        };
        format!("{range}, {}", requests(count))
    }

    /// The share of requests at least as fast as bin `i`'s end.
    fn at_least_as_fast(&self, i: usize) -> f64 {
        let (_, b) = self.range(i);
        let n = self.samples.len().max(1);
        let last = i.saturating_add(1) == self.bin_count();
        fd(self.samples.iter().filter(|s| last || s.ms < b).count()) / fd(n)
    }

    /// The text the compact strip and the percentile row say.
    fn percentiles_words(&self) -> String {
        match (self.percentile(0.5), self.percentile(0.9), self.percentile(0.99)) {
            (Some(a), Some(b), Some(c)) => {
                format!("p50 {}, p90 {}, p99 {}", latency(a), latency(b), latency(c))
            }
            _ => "No requests".to_owned(),
        }
    }
}

/// The `q`-th quantile of `sorted` by nearest rank.
fn quantile(sorted: &[f64], q: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let rank = (q.clamp(0.0, 1.0) * fd(sorted.len())).ceil();
    let i = floor_count(rank).saturating_sub(1).min(sorted.len().saturating_sub(1));
    sorted.get(i).copied()
}

/// `x` rounded up to 1, 2 or 5 times a power of ten, then to a tenth of that.
fn nice_ceil(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 1.0;
    }
    let p = 10_f64.powf(x.log10().floor());
    let step = p / 10.0;
    (x / step).ceil() * step
}

/// A latency as the histogram writes it: `904 ms`, `1.8 s`.
fn latency(ms: f64) -> String {
    format_latency(Some(round_count(ms)))
}

/// `48 requests`.
fn requests(n: usize) -> String {
    let n = u64::try_from(n).unwrap_or(u64::MAX);
    if n == 1 {
        "1 request".to_owned()
    } else {
        format!("{} requests", format_count(n))
    }
}

/// A latency histogram showing `props` (a value, or a closure that reads the samples).
#[must_use]
pub fn latency_histogram<M>(props: impl IntoValue<LatencyHistogramProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let source = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let compact = move || data.with(|p| p.variant == LatencyVariant::Compact);
        show(compact, move || compact_strip(c, data))
            .or_else(move || full(c, data, source))
            .into_element()
    })
    .into_element()
}

/// The one line strip.
fn compact_strip(c: ChatcnHandle, data: Computed<LatencyHistogramProps>) -> gui::Div {
    let counts = Computed::new(move || data.with(LatencyHistogramProps::counts));
    let max = Computed::new(move || counts.with(|c| c.iter().copied().max().unwrap_or(0)).max(1));
    row(8.0)
        .named("latency-histogram")
        .role(Role::Image)
        .aria_label(move || Some(data.with(|p| format!("Latency: {}", p.percentiles_words()))))
        .height(24.0)
        .text_size(12.0)
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .align_items(Align::End)
                .gap(1.0)
                .height(20.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(each(
                    move || (0..counts.with(Vec::len)).collect::<Vec<usize>>(),
                    |i: &usize| *i,
                    move |r| {
                        let i = r.key();
                        let share = move || {
                            let n = counts.with(|c| c.get(i).copied().unwrap_or(0));
                            narrow(fd(n) / fd(max.get())).max(if n > 0 { 0.08 } else { 0.0 })
                        };
                        div()
                            .flex_grow(1.0)
                            .flex_basis(0.0)
                            .height(move || pct(share() * 100.0))
                            .radius(1.0)
                            .background(move || bar_color(c, data, i))
                    },
                )),
        )
        .child(
            text_bound(move || {
                data.with(|p| match (p.percentile(0.5), p.percentile(0.99)) {
                    (Some(a), Some(b)) => format!("{} \u{b7} {}", latency(a), latency(b)),
                    _ => "No requests".to_owned(),
                })
            })
            .named("latency-histogram-compact-text")
            .width(112.0)
            .flex_shrink(0.0)
            .text_align(TextAlign::Right)
            .tabular_nums(true)
            .text_color(move || c.get().fg_muted),
        )
}

/// The colour of bin `i`: over the target red, past p90 amber when there is no target, blue otherwise.
fn bar_color(c: ChatcnHandle, data: Computed<LatencyHistogramProps>, i: usize) -> gui::Color {
    let t = c.get();
    data.with(|p| {
        let (lo, _) = p.range(i);
        match p.target {
            Some(target) if lo >= target => t.status.red.fg,
            Some(_) => t.status.blue.fg,
            None if p.percentile(0.9).is_some_and(|p90| lo >= p90) => t.status.amber.fg,
            None => t.status.blue.fg,
        }
    })
}

/// The plot with its figures, its pills, the card and the drill down.
fn full(c: ChatcnHandle, data: Computed<LatencyHistogramProps>, source: Latest<LatencyHistogramProps>) -> gui::Div {
    let counts = Computed::new(move || data.with(LatencyHistogramProps::counts));
    let max = Computed::new(move || counts.with(|c| c.iter().copied().max().unwrap_or(0)).max(1));
    let n = move || counts.with(Vec::len);
    // The bin pointed at, and the one picked. A pick means a range of times: when new samples move the scale, the
    // pick follows the bin with the same range, or is dropped when no bin has it.
    let hover: Signal<Option<usize>> = Signal::new(None);
    let picked: Signal<Option<usize>> = Signal::new(None);
    let ranges = move || counts.with(Vec::len);
    let _rescale = gui::watch(
        move || data.with(|p| (0..ranges()).map(|i| p.range(i)).collect::<Vec<_>>()),
        move |now, before| {
            let Some(at) = picked.get_untracked() else { return };
            let kept = before.get(at).and_then(|r| now.iter().position(|x| x == r));
            if kept != Some(at) {
                picked.set(kept);
            }
        },
    );
    let handles: Rc<Vec<FocusHandle>> = Rc::new((0..200).map(|_| FocusHandle::new()).collect());
    let stop = Signal::new(0_usize);
    // A pick past the bins there are now (fewer bins given) is dropped.
    let _clamp = gui::watch(n, move |len, _| {
        if picked.get_untracked().is_some_and(|p| p >= *len) {
            picked.set(None);
        }
        if stop.get_untracked() >= *len {
            stop.set(0);
        }
    });
    let figure = move |label: &'static str, q: f64| {
        col(2.0).child(quiet(c, move || label.to_owned())).child(
            text_bound(move || data.with(|p| p.percentile(q).map_or_else(|| "–".to_owned(), latency)))
                .text_size(18.0)
                .font_weight(500)
                .tabular_nums(true),
        )
    };
    let x_of = move |ms: f64| data.with(|p| narrow((ms / p.scale_max()).clamp(0.0, 1.0)) * 100.0);
    let pill_at = move |label: &'static str, q: f64| {
        show(
            move || data.with(|p| p.percentile(q).is_some()),
            move || {
                let ms = move || data.with(|p| p.percentile(q).unwrap_or(0.0));
                div()
                    .named("latency-histogram-pill")
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .top(0.0)
                    .left(move || pct(x_of(ms()).min(88.0)))
                    .height(20.0)
                    .padding_x(8.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .radius(999.0)
                    .border(1.0)
                    .border_color(move || c.get().border_strong)
                    .background(move || c.get().card)
                    .text_size(11.0)
                    .child(text(label).text_color(move || c.get().fg_muted))
                    .child(text_bound(move || latency(ms())).font_weight(500))
            },
        )
    };
    let plot_h = move || data.with(|p| p.height.max(48.0));
    col(12.0)
        .named("latency-histogram")
        .role(Role::Group)
        .aria_label("Latency")
        .text_size(13.0)
        .text_color(move || c.get().fg)
        .child(
            row(24.0)
                .align_items(Align::End)
                .child(
                    row(24.0)
                        .named("latency-histogram-figures")
                        .role(Role::Group)
                        .aria_label(move || Some(data.with(LatencyHistogramProps::percentiles_words)))
                        .child(figure("p50", 0.5))
                        .child(figure("p90", 0.9))
                        .child(figure("p99", 0.99))
                        .child(
                            col(2.0).child(quiet(c, || "Requests".to_owned())).child(
                                text_bound(move || {
                                    data.with(|p| format_count(u64::try_from(p.samples.len()).unwrap_or(0)))
                                })
                                .text_size(18.0)
                                .font_weight(500)
                                .tabular_nums(true),
                            ),
                        ),
                )
                .child(div().flex_grow(1.0))
                .child(show(
                    move || data.with(|p| p.over_target().is_some()),
                    move || {
                        crate::observability::parts::pill(
                            c,
                            || crate::observability::parts::Tone::Bad,
                            move || {
                                data.with(|p| {
                                    let share = p.over_target().unwrap_or(0.0);
                                    format!(
                                        "{}% over the {} target",
                                        round_count(share * 100.0),
                                        latency(p.target.unwrap_or(0.0))
                                    )
                                })
                            },
                        )
                        .named("latency-histogram-over")
                    },
                )),
        )
        .child(
            div()
                .position(Position::Relative)
                .height(24.0)
                .child(pill_at("p50", 0.5))
                .child(pill_at("p90", 0.9))
                .child(pill_at("p99", 0.99)),
        )
        .child(
            div()
                .position(Position::Relative)
                .height(plot_h)
                .on_hover(move |on| {
                    if !on {
                        hover.set(None);
                    }
                })
                .child(show(
                    move || data.with(|p| p.target.is_some()),
                    move || {
                        div()
                            .named("latency-histogram-target")
                            .aria_hidden(true)
                            .pass_through()
                            .position(Position::Absolute)
                            .top(0.0)
                            .bottom(0.0)
                            .right(0.0)
                            .left(move || pct(x_of(data.with(|p| p.target.unwrap_or(0.0)))))
                            .border_left(1.0)
                            .border_color(move || c.get().status.red.fg.opacity(0.6))
                            .background(move || c.get().status.red.fg.opacity(0.08))
                            .child(
                                text_bound(move || format!("Over {}", latency(data.with(|p| p.target.unwrap_or(0.0)))))
                                    .position(Position::Absolute)
                                    .top(4.0)
                                    .right(6.0)
                                    .text_size(11.0)
                                    .font_weight(500)
                                    .text_color(move || c.get().status.red.fg),
                            )
                    },
                ))
                .child(
                    div()
                        .named("latency-histogram-bins")
                        .role(Role::Group)
                        .aria_label("Bins")
                        .position(Position::Absolute)
                        .inset(0.0)
                        .display(Display::Flex)
                        .align_items(Align::End)
                        .gap(2.0)
                        .child(each(
                            move || (0..n()).collect::<Vec<usize>>(),
                            |i: &usize| *i,
                            move |r| {
                                let i = r.key();
                                let handles = handles.clone();
                                let handle = handles.get(i).copied().unwrap_or_default();
                                let count = move || counts.with(|c| c.get(i).copied().unwrap_or(0));
                                let on = move || picked.get() == Some(i);
                                let lit = move || hover.get() == Some(i) || on();
                                let it = Interaction::new();
                                div()
                                    .named("latency-histogram-bin")
                                    .interaction(it)
                                    .role(Role::Button)
                                    .aria_label(move || Some(data.with(|p| p.describe(i, count()))))
                                    .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
                                    .track_focus(handle)
                                    .tab_stop(move || stop.get() == i)
                                    .flex_grow(1.0)
                                    .flex_basis(0.0)
                                    .height(pct(100.0))
                                    .display(Display::Flex)
                                    .align_items(Align::End)
                                    .cursor(Cursor::Pointer)
                                    .ring(move || it.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                    .on_hover(move |inside| {
                                        if inside {
                                            hover.set(Some(i));
                                        }
                                    })
                                    .on_click(move |_| {
                                        stop.set(i);
                                        picked.set(if picked.get_untracked() == Some(i) {
                                            None
                                        } else {
                                            Some(i)
                                        });
                                    })
                                    .on_key_down(move |ev| {
                                        let len = gui::untrack(n);
                                        let to = match ev.key {
                                            Key::Named(NamedKey::ArrowRight) => {
                                                i.saturating_add(1).min(len.saturating_sub(1))
                                            }
                                            Key::Named(NamedKey::ArrowLeft) => i.saturating_sub(1),
                                            Key::Named(NamedKey::Home) => 0,
                                            Key::Named(NamedKey::End) => len.saturating_sub(1),
                                            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                                                picked.set(if picked.get_untracked() == Some(i) {
                                                    None
                                                } else {
                                                    Some(i)
                                                });
                                                return true;
                                            }
                                            Key::Named(NamedKey::Escape) if picked.get_untracked().is_some() => {
                                                picked.set(None);
                                                return true;
                                            }
                                            _ => return false,
                                        };
                                        stop.set(to);
                                        hover.set(Some(to));
                                        if let Some(h) = handles.get(to) {
                                            h.focus();
                                        }
                                        true
                                    })
                                    .child(
                                        div()
                                            .aria_hidden(true)
                                            .width(pct(100.0))
                                            .height(move || {
                                                let n = count();
                                                let h = narrow(fd(n) / fd(max.get()));
                                                pct(if n > 0 { h.max(0.02) * 100.0 } else { 0.0 })
                                            })
                                            .min_height(move || if count() > 0 { 2.0 } else { 0.0 })
                                            .radius(3.0)
                                            .background(move || {
                                                let col = bar_color(c, data, i);
                                                if lit() || hover.get().is_none() {
                                                    col
                                                } else {
                                                    col.opacity(0.7)
                                                }
                                            }),
                                    )
                            },
                        )),
                )
                .child(show(
                    move || hover.get().is_some(),
                    move || {
                        let at = move || hover.get().unwrap_or(0);
                        col(2.0)
                            .named("latency-histogram-card")
                            .aria_hidden(true)
                            .pass_through()
                            .position(Position::Absolute)
                            .top(8.0)
                            .left(move || pct((narrow(fd(at()) / fd(n().max(1))) * 100.0).min(70.0)))
                            .padding(8.0)
                            .radius(move || c.get().radius.md)
                            .border(1.0)
                            .border_color(move || c.get().border)
                            .background(move || c.get().surface)
                            .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
                            .text_size(12.0)
                            .child(
                                text_bound(move || {
                                    data.with(|p| p.describe(at(), counts.with(|c| c.get(at()).copied().unwrap_or(0))))
                                })
                                .font_weight(500),
                            )
                            .child(quiet(c, move || {
                                data.with(|p| {
                                    format!("{}% at least this fast", round_count(p.at_least_as_fast(at()) * 100.0))
                                })
                            }))
                    },
                )),
        )
        .child(axis(c, data))
        .child(show(
            move || picked.get().is_some(),
            move || drill(c, data, source, picked),
        ))
}

/// The axis under the plot: 0 and whole steps.
fn axis(c: ChatcnHandle, data: Computed<LatencyHistogramProps>) -> gui::Div {
    let ticks = move || {
        data.with(|p| {
            let max = p.scale_max();
            let step = nice_ceil(max / 3.0);
            let mut out = Vec::new();
            let mut k = 0_u32;
            while f64::from(k) * step <= max * 0.98 && k < 10 {
                out.push(k);
                k = k.saturating_add(1);
            }
            out
        })
    };
    div()
        .aria_hidden(true)
        .position(Position::Relative)
        .height(16.0)
        .text_size(11.0)
        .text_color(move || c.get().fg_muted)
        .child(each(
            ticks,
            |k: &u32| *k,
            move |r| {
                let k = r.key();
                let ms = move || data.with(|p| f64::from(k) * nice_ceil(p.scale_max() / 3.0));
                text_bound(move || if k == 0 { "0".to_owned() } else { latency(ms()) })
                    .position(Position::Absolute)
                    .top(0.0)
                    .left(move || pct(data.with(|p| narrow(ms() / p.scale_max()) * 100.0)))
            },
        ))
}

/// The picked bin's requests, slowest first; with `on_open` each is a button.
fn drill(
    c: ChatcnHandle,
    data: Computed<LatencyHistogramProps>,
    source: Latest<LatencyHistogramProps>,
    picked: Signal<Option<usize>>,
) -> gui::Div {
    let rows = move || {
        let Some(bin) = picked.get() else { return Vec::new() };
        data.with(|p| {
            let max = p.scale_max();
            let mut list: Vec<(usize, String)> = p
                .samples
                .iter()
                .enumerate()
                .filter(|(_, s)| s.ms.is_finite() && p.bin_of(s.ms.max(0.0), max) == bin)
                .map(|(i, s)| (i, s.id.clone()))
                .collect();
            list.sort_by(|a, b| {
                let ms = |i: usize| p.samples.get(i).map_or(0.0, |s| s.ms);
                ms(b.0).total_cmp(&ms(a.0))
            });
            list.truncate(50);
            list
        })
    };
    col(0.0)
        .named("latency-histogram-requests")
        .role(Role::List)
        .aria_label(move || {
            Some(data.with(|p| {
                let bin = picked.get().unwrap_or(0);
                p.describe(bin, p.counts().get(bin).copied().unwrap_or(0))
            }))
        })
        .border_top(1.0)
        .border_color(move || c.get().border)
        .padding_top(8.0)
        .child(each(
            rows,
            |(_, id): &(usize, String)| id.clone(),
            move |r| {
                let r2 = r;
                let sample = Computed::new(move || {
                    let i = r2.with_item(|(i, _)| *i);
                    data.with(|p| p.samples.get(i).cloned().unwrap_or_default())
                });
                let openable = move || data.with(|p| p.on_open.is_some());
                let it = Interaction::new();
                row(12.0)
                    .named("latency-histogram-request")
                    .interaction(it)
                    .role(move || if openable() { Role::Button } else { Role::ListItem })
                    .focusable()
                    .tab_stop(openable)
                    .height(28.0)
                    .padding_x(6.0)
                    .radius(move || c.get().radius.sm)
                    .background(move || (openable() && it.hovered()).then(|| c.get().fill))
                    .ring(move || it.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .cursor(move || Some(if openable() { Cursor::Pointer } else { Cursor::Default }))
                    .on_click(move |_| {
                        let id = gui::untrack(|| sample.with(|s| s.id.clone()));
                        if let Some(f) = source.now(|p| p.on_open.clone()) {
                            let _ = f.call(id);
                        }
                    })
                    .on_key_down(move |ev| {
                        if matches!(ev.key, Key::Named(NamedKey::Enter | NamedKey::Space)) {
                            let id = gui::untrack(|| sample.with(|s| s.id.clone()));
                            if let Some(f) = source.now(|p| p.on_open.clone()) {
                                let _ = f.call(id);
                                return true;
                            }
                        }
                        false
                    })
                    .child(
                        text_bound(move || sample.with(|s| s.id.clone()))
                            .font_family(move || c.mono())
                            .text_size(12.0)
                            .text_color(move || if openable() { c.get().fg } else { c.get().fg_muted }),
                    )
                    .child(
                        text_bound(move || sample.with(|s| s.label.clone().unwrap_or_default()))
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .truncate(true)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        text_bound(move || sample.with(|s| latency(s.ms)))
                            .tabular_nums(true)
                            .font_weight(500),
                    )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_bins_and_the_scale_follow_the_samples() {
        let samples: Vec<LatencySample> = (1..=100_u32)
            .map(|i| LatencySample::new(format!("r{i}"), f64::from(i) * 10.0))
            .collect();
        let p = LatencyHistogramProps::new(samples).bins(10);
        assert_eq!(p.percentile(0.5), Some(500.0));
        assert_eq!(p.percentile(0.99), Some(990.0));
        assert_eq!(p.counts().iter().sum::<usize>(), 100);
        // An outlier lands in the last bin and does not stretch the scale.
        let mut s = p.samples;
        s.push(LatencySample::new("slow", 60_000.0));
        let q = LatencyHistogramProps::new(s).bins(10);
        assert_eq!(q.scale_max(), 1_100.0);
        assert_eq!(q.counts().last().copied(), Some(3));
        assert_eq!(latency(1_800.0), "1.8 s");
    }
}
