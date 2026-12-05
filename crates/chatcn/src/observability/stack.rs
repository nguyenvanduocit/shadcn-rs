//! The stacked plot the cost explorer and the token breakdown chart share: columns (or bands) of series per slot, a
//! y scale with round ticks, an optional dashed target, the card of the slot pointed at or arrowed to, and series
//! lit from outside (a table row, a legend pill) or by pointing at a segment.
//!
//! The plot is one Tab stop: the arrows, Home and End move between slots and show each one's card; Escape hides it.
//! Keyboard moves are instant. A hidden table lists every number for readers.

use gui::component::{each, show};
use gui::prelude::*;
use gui::{Color, Computed, Div, Key, NamedKey, Role, Signal, div, text_bound};

use crate::observability::parts::{Mark, Sketch, col, fd, fl, narrow, quiet, row, sketch};
use crate::theme::ChatcnHandle;

/// How the plot's figures read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Figures {
    /// Money in a currency, whole on the axis.
    Money(String),
    /// Token counts, compact.
    Tokens,
}

impl Figures {
    pub(crate) fn exact(&self, v: f64) -> String {
        match self {
            Self::Money(cur) => money(v, cur),
            Self::Tokens => crate::agents::format_count(crate::observability::parts::round_count(v)),
        }
    }

    fn tick(&self, v: f64) -> String {
        match self {
            Self::Money(cur) => crate::observability::parts::format_money_whole(v, cur),
            Self::Tokens => crate::code::format_tokens(crate::observability::parts::round_count(v)),
        }
    }
}

/// Money with the currency's minor units: `$265.70`.
pub(crate) fn money(v: f64, currency: &str) -> String {
    crate::generative_ui::format_money_exact(v, currency)
}

/// What the plot draws.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StackModel {
    /// A key per slot (a day).
    pub(crate) slots: Vec<String>,
    /// What each slot is called under the plot.
    pub(crate) labels: Vec<String>,
    /// The series, bottom first.
    pub(crate) series: Vec<String>,
    /// Each series' colour.
    pub(crate) colors: Vec<Color>,
    /// Per slot, per series.
    pub(crate) values: Vec<Vec<f64>>,
    /// Each slot stacks to 100 percent.
    pub(crate) share: bool,
    /// Bands instead of columns.
    pub(crate) area: bool,
    /// A dashed target per slot.
    pub(crate) target: Option<f64>,
    /// What the target says: "Budget $25/day".
    pub(crate) target_label: String,
    /// The plot's height.
    pub(crate) height: f32,
    /// How figures read.
    pub(crate) figures: Figures,
}

impl StackModel {
    fn total(&self, slot: usize) -> f64 {
        self.values
            .get(slot)
            .map_or(0.0, |v| v.iter().map(|x| x.max(0.0)).sum())
    }

    /// The top of the scale and its ticks.
    pub(crate) fn scale(&self) -> (f64, Vec<f64>) {
        if self.share {
            return (1.0, vec![0.0, 0.5, 1.0]);
        }
        let top = (0..self.slots.len())
            .map(|i| self.total(i))
            .fold(self.target.unwrap_or(0.0), f64::max)
            .max(1e-9);
        let raw = top / 3.0;
        let p = 10_f64.powf(raw.log10().floor());
        let step = [1.0, 2.0, 2.5, 5.0, 10.0]
            .iter()
            .map(|m| m * p)
            .find(|s| *s >= raw)
            .unwrap_or(10.0 * p);
        let n = (top / step).ceil().max(1.0);
        let ticks: Vec<f64> = (0..=crate::observability::parts::floor_count(n))
            .map(|k| fd(k) * step)
            .collect();
        (n * step, ticks)
    }

    /// Segment `s` of slot `i`: its bottom and height as shares of the plot.
    fn segment(&self, i: usize, s: usize, top: f64) -> (f32, f32) {
        let Some(v) = self.values.get(i) else { return (0.0, 0.0) };
        let total = self.total(i);
        let unit = if self.share {
            if total > 0.0 { 1.0 / total } else { 0.0 }
        } else {
            1.0 / top.max(1e-9)
        };
        let below: f64 = v.iter().take(s).map(|x| x.max(0.0)).sum();
        let own = v.get(s).copied().unwrap_or(0.0).max(0.0);
        (narrow(below * unit), narrow(own * unit))
    }

    /// The slot in words, for its card and the hidden table: "Oct 15: $19.20".
    pub(crate) fn describe(&self, i: usize) -> String {
        let label = self.labels.get(i).cloned().unwrap_or_default();
        format!("{label}: {}", self.figures.exact(self.total(i)))
    }
}

/// The plot of `m`: `active` is the slot pointed at or arrowed to, `lit()` the series lit from outside, and
/// `pointed` is written with the series under the pointer.
pub(crate) fn stack_plot(
    c: ChatcnHandle,
    name: &'static str,
    label: impl Fn() -> String + 'static,
    m: Computed<StackModel>,
    active: Signal<Option<usize>>,
    lit: impl Fn() -> Option<usize> + Copy + 'static,
    pointed: Signal<Option<usize>>,
) -> Div {
    let n = move || m.with(|m| m.slots.len());
    let height = move || m.with(|m| m.height.max(64.0));
    let gutter = 44.0;
    let y_ticks = move || m.with(|m| m.scale().1);
    let plot = div()
        .named(name)
        .role(Role::Image)
        .aria_label(move || Some(label()))
        .aria_description(move || active.get().map(|i| m.with(|m| m.describe(i))).unwrap_or_default())
        .focusable()
        .position(Position::Relative)
        .flex_grow(1.0)
        .min_width(0.0)
        .height(height)
        .with_interaction(|d, i| d.ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent))))
        .on_hover(move |on| {
            if !on {
                active.set(None);
                pointed.set(None);
            }
        })
        .on_key_down(move |ev| {
            let len = gui::untrack(n);
            if len == 0 {
                return false;
            }
            let last = len.saturating_sub(1);
            let at = active.get_untracked();
            let to = match ev.key {
                Key::Named(NamedKey::ArrowRight) => at.map_or(0, |a| a.saturating_add(1).min(last)),
                Key::Named(NamedKey::ArrowLeft) => at.map_or(last, |a| a.saturating_sub(1)),
                Key::Named(NamedKey::Home) => 0,
                Key::Named(NamedKey::End) => last,
                Key::Named(NamedKey::Escape) if at.is_some() => {
                    active.set(None);
                    return true;
                }
                _ => return false,
            };
            active.set(Some(to));
            true
        })
        // Grid lines and the target, drawn.
        .child(sketch(move || {
            let t = c.get();
            m.with(|m| {
                let (top, ticks) = m.scale();
                let mut marks: Vec<Mark> = ticks
                    .iter()
                    .map(|v| {
                        let y = 1.0 - narrow(v / top);
                        Mark::Line {
                            pts: vec![(0.0, y), (1.0, y)],
                            color: t.border,
                            width: 1.0,
                            dash: (*v > 0.0).then_some((2.0, 4.0)),
                        }
                    })
                    .collect();
                if let (Some(target), false) = (m.target, m.share) {
                    let y = 1.0 - narrow(target / top);
                    marks.push(Mark::Line {
                        pts: vec![(0.0, y), (1.0, y)],
                        color: t.fg_muted,
                        width: 1.0,
                        dash: Some((4.0, 4.0)),
                    });
                }
                if m.area {
                    marks.extend(bands(m, top, lit(), &t));
                }
                Sketch { marks, relative: true }
            })
        }))
        .child(show(
            move || m.with(|m| !m.area),
            move || {
                div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .display(Display::Flex)
                    .gap(move || if n() > 20 { 2.0 } else { 8.0 })
                    .padding_x(4.0)
                    .child(each(
                        move || {
                            m.with(|m| {
                                m.slots
                                    .iter()
                                    .enumerate()
                                    .map(|(i, k)| (i, k.clone()))
                                    .collect::<Vec<_>>()
                            })
                        },
                        |(_, k): &(usize, String)| k.clone(),
                        move |r| column(c, m, r, active, lit, pointed),
                    ))
            },
        ))
        .child(show(
            move || m.with(|m| m.area),
            move || {
                // Bands: the pointer picks the slot under it.
                div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .on_pointer_move(move |ev| {
                        let len = gui::untrack(n);
                        if len == 0 || ev.bounds.width <= 0.0 {
                            return;
                        }
                        let x = ((ev.x - ev.bounds.x) / ev.bounds.width).clamp(0.0, 0.999);
                        let at = crate::observability::parts::floor_count(f64::from(x) * fd(len));
                        if active.get_untracked() != Some(at) {
                            active.set(Some(at));
                        }
                    })
            },
        ))
        .child(show(
            move || m.with(|m| m.target.is_some() && !m.share),
            move || {
                div()
                    .named("stack-target")
                    .aria_hidden(true)
                    .pass_through()
                    .position(Position::Absolute)
                    .left(8.0)
                    .top(move || {
                        m.with(|m| {
                            let (top, _) = m.scale();
                            pct((1.0 - narrow(m.target.unwrap_or(0.0) / top)) * 100.0)
                        })
                    })
                    .margin_top(-10.0)
                    .height(20.0)
                    .padding_x(8.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .radius(999.0)
                    .border(1.0)
                    .border_color(move || c.get().border_strong)
                    .background(move || c.get().bg)
                    .text_size(11.0)
                    .text_color(move || c.get().fg_muted)
                    .child(text_bound(move || m.with(|m| m.target_label.clone())))
            },
        ))
        .child(show(move || active.get().is_some(), move || card(c, m, active, lit)));
    col(6.0)
        .min_width(0.0)
        .child(
            row(0.0)
                .align_items(Align::Stretch)
                .child(
                    div()
                        .aria_hidden(true)
                        .width(gutter)
                        .flex_shrink(0.0)
                        .position(Position::Relative)
                        .text_size(11.0)
                        .text_color(move || c.get().fg_muted)
                        .child(each(
                            move || (0..y_ticks().len()).collect::<Vec<usize>>(),
                            |k: &usize| *k,
                            move |r| {
                                let k = r.key();
                                let v = move || y_ticks().get(k).copied().unwrap_or(0.0);
                                text_bound(move || {
                                    m.with(|m| {
                                        if m.share {
                                            format!("{}%", crate::observability::parts::round_count(v() * 100.0))
                                        } else {
                                            m.figures.tick(v())
                                        }
                                    })
                                })
                                .position(Position::Absolute)
                                .right(8.0)
                                .top(move || {
                                    let top = m.with(|m| m.scale().0);
                                    pct((1.0 - narrow(v() / top)) * 100.0)
                                })
                                .margin_top(-7.0)
                            },
                        )),
                )
                .child(plot),
        )
        .child(
            row(0.0)
                .aria_hidden(true)
                .padding_left(gutter)
                .text_size(11.0)
                .text_color(move || c.get().fg_muted)
                .child(each(
                    move || {
                        m.with(|m| {
                            m.slots
                                .iter()
                                .enumerate()
                                .map(|(i, k)| (i, k.clone()))
                                .collect::<Vec<_>>()
                        })
                    },
                    |(_, k): &(usize, String)| k.clone(),
                    move |r| {
                        let r2 = r;
                        let i = move || r2.with_item(|(i, _)| *i);
                        let every = move || {
                            let len = n();
                            if len > 21 {
                                7
                            } else if len > 14 {
                                2
                            } else {
                                1
                            }
                        };
                        text_bound(move || {
                            let i = i();
                            if i.is_multiple_of(every()) {
                                m.with(|m| m.labels.get(i).cloned().unwrap_or_default())
                            } else {
                                String::new()
                            }
                        })
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .min_width(0.0)
                        .nowrap(true)
                        .text_align(TextAlign::Center)
                    },
                )),
        )
        .child(hidden_table(m))
}

/// One column: its segments bottom up, a gap between kinds.
fn column(
    c: ChatcnHandle,
    m: Computed<StackModel>,
    r: gui::component::Row<(usize, String), String>,
    active: Signal<Option<usize>>,
    lit: impl Fn() -> Option<usize> + Copy + 'static,
    pointed: Signal<Option<usize>>,
) -> Div {
    let r2 = r;
    let slot = move || r2.with_item(|(i, _)| *i);
    div()
        .named("stack-column")
        .position(Position::Relative)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(1.0)
        .height(pct(100.0))
        .on_hover(move |on| {
            if on {
                active.set(Some(gui::untrack(slot)));
            }
        })
        .child(each(
            move || (0..m.with(|m| m.series.len())).collect::<Vec<usize>>(),
            |s: &usize| *s,
            move |sr| {
                let s = sr.key();
                let geo = move || m.with(|m| m.segment(slot(), s, m.scale().0));
                div()
                    .named("stack-segment")
                    .position(Position::Absolute)
                    .left(0.0)
                    .right(0.0)
                    .bottom(move || pct(geo().0 * 100.0))
                    .height(move || pct(geo().1 * 100.0))
                    .padding_top(move || if geo().1 > 0.0 { 2.0 } else { 0.0 })
                    .on_hover(move |on| pointed.set(on.then_some(s)))
                    .child(div().height(pct(100.0)).radius(3.0).background(move || {
                        let base = m.with(|m| m.colors.get(s).copied()).unwrap_or(c.get().fg_muted);
                        let focus = lit().or(pointed.get());
                        let here = active.get() == Some(slot());
                        match focus {
                            Some(f) if f == s => base,
                            Some(_) => base.opacity(0.25),
                            None if active.get().is_some() && !here => base.opacity(0.55),
                            None => base.opacity(0.85),
                        }
                    }))
            },
        ))
}

/// The bands of an area plot, bottom series first.
fn bands(m: &StackModel, top: f64, lit: Option<usize>, t: &crate::theme::ChatcnTokens) -> Vec<Mark> {
    let n = m.slots.len();
    if n == 0 {
        return Vec::new();
    }
    let x = |i: usize| if n <= 1 { 0.5 } else { fl(i) / fl(n.saturating_sub(1)) };
    let mut out = Vec::new();
    for s in 0..m.series.len() {
        let lower: Vec<(f32, f32)> = (0..n).map(|i| (x(i), 1.0 - m.segment(i, s, top).0)).collect();
        let upper: Vec<(f32, f32)> = (0..n)
            .map(|i| {
                let (b, h) = m.segment(i, s, top);
                (x(i), 1.0 - b - h)
            })
            .collect();
        let mut pts = upper.clone();
        pts.extend(lower.into_iter().rev());
        let base = m.colors.get(s).copied().unwrap_or(t.fg_muted);
        let color = match lit {
            Some(l) if l == s => base,
            Some(_) => base.opacity(0.25),
            None => base.opacity(0.75),
        };
        out.push(Mark::Fill { pts, color });
        out.push(Mark::Line {
            pts: upper,
            color: base,
            width: 1.0,
            dash: None,
        });
    }
    out
}

/// The card of the active slot: its label, each series and the total.
fn card(
    c: ChatcnHandle,
    m: Computed<StackModel>,
    active: Signal<Option<usize>>,
    lit: impl Fn() -> Option<usize> + Copy + 'static,
) -> Div {
    let at = move || active.get().unwrap_or(0);
    col(4.0)
        .named("stack-card")
        .aria_hidden(true)
        .pass_through()
        .position(Position::Absolute)
        .top(4.0)
        .left(move || {
            let n = m.with(|m| m.slots.len()).max(1);
            let x = fl(at()) / fl(n);
            pct(if x > 0.6 {
                (x - 0.32).max(0.0) * 100.0
            } else {
                (x + 0.04) * 100.0
            })
        })
        .width(200.0)
        .padding(10.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().surface)
        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
        .text_size(12.0)
        .child(text_bound(move || m.with(|m| m.labels.get(at()).cloned().unwrap_or_default())).font_weight(600))
        .child(each(
            move || (0..m.with(|m| m.series.len())).rev().collect::<Vec<usize>>(),
            |s: &usize| *s,
            move |r| {
                let s = r.key();
                let value = move || m.with(|m| m.values.get(at()).and_then(|v| v.get(s)).copied().unwrap_or(0.0));
                row(6.0)
                    .opacity(move || match lit() {
                        Some(l) if l != s => 0.5,
                        _ => 1.0,
                    })
                    .child(
                        div()
                            .size(8.0)
                            .radius(2.0)
                            .flex_shrink(0.0)
                            .background(move || m.with(|m| m.colors.get(s).copied()).unwrap_or(c.get().fg_muted)),
                    )
                    .child(
                        text_bound(move || m.with(|m| m.series.get(s).cloned().unwrap_or_default()))
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .truncate(true)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(text_bound(move || m.with(|m| m.figures.exact(value()))).tabular_nums(true))
            },
        ))
        .child(
            row(6.0)
                .padding_top(4.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(quiet(c, || "Total".to_owned()).flex_grow(1.0))
                .child(
                    text_bound(move || m.with(|m| m.figures.exact(m.total(at()))))
                        .font_weight(600)
                        .tabular_nums(true),
                ),
        )
}

/// Every slot's total for readers, out of sight.
fn hidden_table(m: Computed<StackModel>) -> Div {
    div()
        .named("stack-table")
        .role(Role::List)
        .aria_label("Every day")
        .position(Position::Absolute)
        .size(1.0)
        .overflow(Overflow::Hidden)
        .opacity(0.0)
        .pass_through()
        .child(each(
            move || {
                m.with(|m| {
                    m.slots
                        .iter()
                        .enumerate()
                        .map(|(i, k)| (i, k.clone()))
                        .collect::<Vec<_>>()
                })
            },
            |(_, k): &(usize, String)| k.clone(),
            move |r| {
                let r2 = r;
                div()
                    .role(Role::ListItem)
                    .aria_label(move || Some(m.with(|m| m.describe(r2.with_item(|(i, _)| *i)))))
            },
        ))
}
