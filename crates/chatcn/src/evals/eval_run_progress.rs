//! Eval run progress: a live pass and fail tally while an eval runs. `Dots` draws a square per case in order, `Bar`
//! one stacked bar for the run; [`eval_suite_ring`] shows one suite as arcs with the pass rate of its finished cases
//! in the middle. Passed cases are gray and only failures and errors take a hue, so problems stand out in a big run.
//! The tally is a polite live region. The squares draw as one picture however many cases there are (no node per
//! case); the reader hears the picture named with the counts and the numbers of the failed and errored cases, which
//! carries what a hidden label per square would, without thousands of stops.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Color, Computed, Element, Live, Role, Signal, div, text, text_bound};

use crate::data::parts::{canvas, fill, fl, px32, rounded, stroke};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// Where one case is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EvalCase {
    /// Not started.
    #[default]
    Pending,
    /// Being scored.
    Running,
    /// Passed.
    Pass,
    /// Failed.
    Fail,
    /// The scorer or the model errored.
    Error,
}

impl EvalCase {
    fn word(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Pass => "passed",
            Self::Fail => "failed",
            Self::Error => "errored",
        }
    }
}

/// How a run's cases are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EvalRunVariant {
    /// A square per case, in order.
    #[default]
    Dots,
    /// One stacked bar.
    Bar,
}

/// The counts of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EvalTally {
    /// Every case.
    pub total: usize,
    /// Passed.
    pub passed: usize,
    /// Failed.
    pub failed: usize,
    /// Errored.
    pub errored: usize,
    /// Being scored.
    pub running: usize,
}

impl EvalTally {
    /// The counts of `cases`.
    #[must_use]
    pub fn of(cases: &[EvalCase]) -> Self {
        let n = |k: EvalCase| cases.iter().filter(|c| **c == k).count();
        Self {
            total: cases.len(),
            passed: n(EvalCase::Pass),
            failed: n(EvalCase::Fail),
            errored: n(EvalCase::Error),
            running: n(EvalCase::Running),
        }
    }

    /// Cases with a result.
    #[must_use]
    pub fn finished(&self) -> usize {
        self.passed.saturating_add(self.failed).saturating_add(self.errored)
    }

    /// The pass rate of finished cases, 0 to 1; `None` before any finished.
    #[must_use]
    pub fn pass_rate(&self) -> Option<f64> {
        let done = self.finished();
        (done > 0).then(|| fl(self.passed) / fl(done))
    }

    /// `40 cases` once every case finished, else `22 of 40`.
    fn progress(&self) -> String {
        if self.finished() == self.total && self.total > 0 {
            format!("{} cases", self.total)
        } else {
            format!("{} of {}", self.finished(), self.total)
        }
    }

    /// A share of the run, 0 to 100.
    fn share(&self, n: usize) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            px32(fl(n) / fl(self.total) * 100.0)
        }
    }
}

/// The colour of a case.
fn case_color(t: &ChatcnTokens, k: EvalCase) -> Color {
    match k {
        EvalCase::Pending => t.fill,
        EvalCase::Running => t.gray.get(500),
        EvalCase::Pass => t.gray.get(400),
        EvalCase::Fail => t.status.red.fg,
        EvalCase::Error => t.status.amber.fg,
    }
}

/// Case numbers (from one) of `cases` in state `k`, as `3, 9, 17`, at most `cap` then `and N more`.
fn numbers(cases: &[EvalCase], k: EvalCase, cap: usize) -> String {
    let all: Vec<usize> = cases
        .iter()
        .enumerate()
        .filter(|(_, c)| **c == k)
        .map(|(i, _)| i.saturating_add(1))
        .collect();
    let shown: Vec<String> = all.iter().take(cap).map(ToString::to_string).collect();
    let more = all.len().saturating_sub(cap);
    if more > 0 {
        format!("{} and {more} more", shown.join(", "))
    } else {
        shown.join(", ")
    }
}

/// What the reader hears of the run's picture.
fn spoken(cases: &[EvalCase]) -> String {
    let t = EvalTally::of(cases);
    let mut s = format!(
        "{} cases: {} passed, {} failed, {} errored, {} running, {} pending.",
        t.total,
        t.passed,
        t.failed,
        t.errored,
        t.running,
        t.total.saturating_sub(t.finished()).saturating_sub(t.running)
    );
    for k in [EvalCase::Fail, EvalCase::Error] {
        let n = numbers(cases, k, 50);
        if !n.is_empty() {
            s.push_str(&format!(" {} cases {n}.", capital(k.word())));
        }
    }
    s
}

fn capital(w: &str) -> String {
    let mut c = w.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// An eval run's props.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EvalRunProgressProps {
    /// One per case, in order.
    pub cases: Vec<EvalCase>,
    /// The run's name.
    pub title: String,
    /// Squares or a bar.
    pub variant: EvalRunVariant,
}

impl EvalRunProgressProps {
    setters!(cases: Vec<EvalCase>, title: String, variant: EvalRunVariant);
}

/// A square's side and the gap between squares.
const SQUARE: f32 = 10.0;
const GAP: f32 = 4.0;

/// How many squares fit across `w`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::as_conversions,
    reason = "a small non-negative count of squares across a width"
)]
fn per_row(w: f32) -> usize {
    (((w + GAP) / (SQUARE + GAP)).floor().max(1.0)) as usize
}

/// The squares in a box `w` wide.
fn squares(t: &ChatcnTokens, cases: &[EvalCase], w: f32) -> Vec<gui::Figure> {
    let n = per_row(w);
    cases
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let (r, c) = (i.checked_div(n).unwrap_or(0), i.checked_rem(n).unwrap_or(0));
            let (x, y) = (px32(fl(c)) * (SQUARE + GAP), px32(fl(r)) * (SQUARE + GAP));
            fill(rounded(x, y, SQUARE, SQUARE, 3.0), case_color(t, *k))
        })
        .collect()
}

/// The tally line: passed, failed, errored when there are any, and progress. A polite live region.
fn tally(c: ChatcnHandle, t: impl Fn() -> EvalTally + Copy + 'static) -> gui::Div {
    let count = move |n: fn(&EvalTally) -> usize, word: &'static str, red: bool| {
        div()
            .display(Display::Flex)
            .gap(4.0)
            .child(
                text_bound(move || n(&t()).to_string())
                    .font_weight(600)
                    .tabular_nums(true)
                    .text_color(move || {
                        if red && n(&t()) > 0 {
                            c.get().status.red.fg
                        } else {
                            c.get().fg
                        }
                    }),
            )
            .child(text(word))
    };
    div()
        .named("eval-run-progress-tally")
        .role(Role::Status)
        .aria_live(Live::Polite)
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(12.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(count(|t| t.passed, "passed", false))
        .child(count(|t| t.failed, "failed", true))
        .child(show(
            move || t().errored > 0,
            move || count(|t| t.errored, "errored", false),
        ))
        .child(text_bound(move || t().progress()).tabular_nums(true))
}

/// A live tally of an eval run (a value or a closure; every field may change while mounted).
pub fn eval_run_progress<M>(props: impl IntoValue<EvalRunProgressProps, M>) -> Element {
    let source = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&source));
        let counts = Computed::new(move || data.with(|p| EvalTally::of(&p.cases)));
        let t = move || counts.get();
        let width = Signal::new(0.0_f32);
        div()
            .named("eval-run-progress")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .width(pct(100.0))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Between)
                    .flex_wrap(true)
                    .gap(12.0)
                    .child(
                        text_bound(move || data.with(|p| p.title.clone()))
                            .named("eval-run-progress-title")
                            .text_size(13.0)
                            .font_weight(500)
                            .text_color(move || c.get().fg),
                    )
                    .child(tally(c, t)),
            )
            .child(
                show(
                    move || data.with(|p| p.variant == EvalRunVariant::Bar),
                    move || run_bar(c, t),
                )
                .or_else(move || {
                    div()
                        .named("eval-run-progress-dots")
                        .role(Role::Image)
                        .aria_label(move || Some(data.with(|p| spoken(&p.cases))))
                        .position(Position::Relative)
                        .width(pct(100.0))
                        .height(move || {
                            let n = data.with(|p| p.cases.len());
                            let per = per_row(width.get());
                            let rows = n.div_ceil(per).max(1);
                            px32(fl(rows)) * (SQUARE + GAP) - GAP
                        })
                        .on_measured(move |gui::Placed { bounds: b, .. }| {
                            if (width.get_untracked() - b.width).abs() > 0.5 {
                                width.set(b.width);
                            }
                        })
                        .child(
                            canvas(move || {
                                let tk = c.get();
                                let w = width.get();
                                data.with(|p| squares(&tk, &p.cases, w))
                            })
                            .position(Position::Absolute)
                            .left(0.0)
                            .top(0.0)
                            .size(pct(100.0))
                            .pass_through(),
                        )
                }),
            )
            .into_element()
    })
    .into_element()
}

/// The stacked bar: passed, failed, errored, running, then the pending track.
fn run_bar(c: ChatcnHandle, t: impl Fn() -> EvalTally + Copy + 'static) -> gui::Div {
    let seg = move |n: fn(&EvalTally) -> usize, k: EvalCase| {
        div()
            .height(pct(100.0))
            .width(move || pct(t().share(n(&t()))))
            .background(move || case_color(&c.get(), k))
    };
    div()
        .named("eval-run-progress-bar")
        .role(Role::Image)
        .aria_label(move || {
            let t = t();
            Some(format!(
                "{} of {} cases finished: {} passed, {} failed, {} errored",
                t.finished(),
                t.total,
                t.passed,
                t.failed,
                t.errored
            ))
        })
        .display(Display::Flex)
        .gap(1.0)
        .width(pct(100.0))
        .height(6.0)
        .radius(3.0)
        .overflow(Overflow::Hidden)
        .background(move || c.get().fill)
        .child(seg(|t| t.passed, EvalCase::Pass))
        .child(seg(|t| t.failed, EvalCase::Fail))
        .child(seg(|t| t.errored, EvalCase::Error))
        .child(seg(|t| t.running, EvalCase::Running))
}

/// A suite ring's props.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EvalSuiteRingProps {
    /// The suite.
    pub name: String,
    /// One per case.
    pub cases: Vec<EvalCase>,
    /// The ring's diameter, px; `None` is 48.
    pub size: Option<u16>,
}

impl EvalSuiteRingProps {
    /// Suite `name` with `cases`.
    #[must_use]
    pub fn new(name: impl Into<String>, cases: Vec<EvalCase>) -> Self {
        Self {
            name: name.into(),
            cases,
            size: None,
        }
    }
    setters!(size: Option<u16>);
}

/// An arc of radius `r` around `(cx, cy)` from turn `a` to turn `b` (0 is twelve o'clock, clockwise).
fn arc(cx: f32, cy: f32, r: f32, a: f32, b: f32) -> gui::PathBuilder {
    let tau = std::f32::consts::TAU;
    let at = |u: f32| (cx + r * (u * tau).sin(), cy - r * (u * tau).cos());
    let (x0, y0) = at(a);
    let mut p = gui::Path::builder().move_to(x0, y0);
    let steps = 48.0 * (b - a).abs();
    let mut k = 1.0_f32;
    while k <= steps.ceil().max(1.0) {
        let (x, y) = at(a + (b - a) * (k / steps.ceil().max(1.0)));
        p = p.line_to(x, y);
        k += 1.0;
    }
    p
}

/// The ring's arcs in a box `d` across.
fn ring(t: &ChatcnTokens, tally: EvalTally, d: f32) -> Vec<gui::Figure> {
    let w = 3.0;
    let (cx, r) = (d / 2.0, d / 2.0 - w / 2.0 - 0.5);
    let mut out = vec![stroke(gui::Path::circle(cx, cx, r), t.fill, w, None)];
    if tally.total == 0 {
        return out;
    }
    let mut at = 0.0_f32;
    let gap = if tally.finished() < tally.total || tally.failed.saturating_add(tally.errored) > 0 {
        0.006
    } else {
        0.0
    };
    for (n, color) in [
        (tally.passed, t.fg),
        (tally.failed, t.status.red.fg),
        (tally.errored, t.status.amber.fg),
    ] {
        if n == 0 {
            continue;
        }
        let span = px32(fl(n) / fl(tally.total));
        let end = at + span;
        if span >= 1.0 {
            out.push(stroke(gui::Path::circle(cx, cx, r), color, w, None));
        } else {
            out.push(stroke(
                arc(cx, cx, r, at + gap, (end - gap).max(at + gap)),
                color,
                w,
                None,
            ));
        }
        at = end;
    }
    out
}

/// One suite as a ring: arcs for passed, failed and errored cases, the pass rate of finished cases in the middle.
pub fn eval_suite_ring<M>(props: impl IntoValue<EvalSuiteRingProps, M>) -> Element {
    let source = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&source));
        let counts = Computed::new(move || data.with(|p| EvalTally::of(&p.cases)));
        let d = move || data.with(|p| f32::from(p.size.unwrap_or(48).max(16)));
        let rate = move || {
            counts
                .get()
                .pass_rate()
                .map_or_else(|| "0%".to_owned(), |r| format!("{:.0}%", r * 100.0))
        };
        div()
            .named("eval-suite-ring")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(12.0)
            .child(
                div()
                    .named("eval-suite-ring-image")
                    .role(Role::Image)
                    .aria_label(move || {
                        let t = counts.get();
                        Some(format!(
                            "{}: {} of {} cases finished, {} passed, {} failed, {} errored, pass rate {}",
                            data.with(|p| p.name.clone()),
                            t.finished(),
                            t.total,
                            t.passed,
                            t.failed,
                            t.errored,
                            rate()
                        ))
                    })
                    .position(Position::Relative)
                    .flex_shrink(0.0)
                    .size(d)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .child(
                        canvas(move || {
                            let tk = c.get();
                            ring(&tk, counts.get(), d())
                        })
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .size(pct(100.0))
                        .pass_through(),
                    )
                    .child(
                        text_bound(rate)
                            .named("eval-suite-ring-rate")
                            .text_size(move || (d() / 4.4).clamp(9.0, 16.0))
                            .font_weight(500)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg),
                    ),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(2.0)
                    .child(
                        text_bound(move || data.with(|p| p.name.clone()))
                            .text_size(13.0)
                            .font_weight(500)
                            .text_color(move || c.get().fg),
                    )
                    .child(
                        div()
                            .named("eval-suite-ring-detail")
                            .display(Display::Flex)
                            .text_size(12.0)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_muted)
                            .child(text_bound(move || counts.get().progress()))
                            .child(show(
                                move || counts.get().failed > 0 && counts.get().finished() == counts.get().total,
                                move || {
                                    text_bound(move || format!(", {} failed", counts.get().failed))
                                        .text_color(move || c.get().status.red.fg)
                                },
                            )),
                    ),
            )
            .into_element()
    })
    .into_element()
}
