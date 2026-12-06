//! Logprob view: a reply with every token shaded by its probability and the alternatives the model nearly chose.
//! Likely tokens stay bare; four amber steps mark doubt, and tokens under the threshold are also underlined so the
//! shading never carries the meaning alone. Hover, click or the arrow keys open a card with the alternatives; moving
//! by key announces them once per move, hovering does not.
//!
//! The summary gives the mean probability, the perplexity and how many tokens fell under the threshold. While the
//! reply streams, tokens append with a caret and the summary waits for the end.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Div, Element, NamedKey, Role, Signal, div, text, text_bound};

use crate::theme::{ChatcnHandle, use_chatcn};

/// A token with its log probability and the alternatives the provider returned.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct LogprobToken {
    /// The token's text.
    pub token: String,
    /// Its natural log probability.
    pub logprob: f64,
    /// The most likely tokens at this place, the chosen one possibly among them.
    pub top: Vec<(String, f64)>,
}

impl LogprobToken {
    /// `token` at `logprob`.
    #[must_use]
    pub fn new(token: impl Into<String>, logprob: f64) -> Self {
        Self {
            token: token.into(),
            logprob,
            top: Vec::new(),
        }
    }

    /// Alternatives as `(token, logprob)`.
    #[must_use]
    pub fn top(mut self, top: Vec<(String, f64)>) -> Self {
        self.top = top;
        self
    }

    /// Its probability, 0 to 1.
    #[must_use]
    pub fn probability(&self) -> f64 {
        prob(self.logprob)
    }
}

fn prob(logprob: f64) -> f64 {
    if logprob.is_finite() {
        logprob.exp().clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Whether the reply is still arriving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum LogprobStatus {
    /// Tokens are still arriving.
    Streaming,
    /// The reply is complete.
    #[default]
    Done,
}

/// A logprob view's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LogprobViewProps {
    /// The reply's tokens.
    pub tokens: Vec<LogprobToken>,
    /// Default done.
    pub status: LogprobStatus,
    /// Underline and count tokens below this probability. Default 0.5.
    pub threshold: f64,
    /// Hide the summary and legend.
    pub hide_summary: bool,
    /// Open the card on one token first.
    pub default_active_index: Option<usize>,
    /// Default 360.
    pub max_height: f32,
}

impl Default for LogprobViewProps {
    fn default() -> Self {
        Self {
            tokens: Vec::new(),
            status: LogprobStatus::Done,
            threshold: 0.5,
            hide_summary: false,
            default_active_index: None,
            max_height: 360.0,
        }
    }
}

impl LogprobViewProps {
    /// A view of `tokens`.
    #[must_use]
    pub fn new(tokens: Vec<LogprobToken>) -> Self {
        Self {
            tokens,
            ..Self::default()
        }
    }
    setters!(status: LogprobStatus, threshold: f64, hide_summary: bool, default_active_index: Option<usize>, max_height: f32);
}

/// The doubt step of probability `p`: 0 bare, 1 to 4 deeper amber.
fn step_of(p: f64) -> u8 {
    if p >= 0.9 {
        0
    } else if p >= 0.7 {
        1
    } else if p >= 0.5 {
        2
    } else if p >= 0.3 {
        3
    } else {
        4
    }
}

fn percent(p: f64) -> String {
    format!("{:.0}%", p * 100.0)
}

/// Whether a token has a usable logprob. One without (`-inf`, NaN) has no chance to show and is left out of every
/// figure, rather than read as certain by one and impossible by another.
fn scored(t: &LogprobToken) -> bool {
    t.logprob.is_finite()
}

/// A token's chance as shown: a percent, or "no logprob".
fn chance(t: &LogprobToken) -> String {
    if scored(t) {
        percent(t.probability())
    } else {
        "no logprob".to_owned()
    }
}

/// The mean probability, perplexity and count under `threshold` of the tokens of `tokens` that have a logprob; `None`
/// when none has one. Tokens without a logprob count in neither figure (see [`logprob_unscored`]).
#[must_use]
pub fn logprob_summary(tokens: &[LogprobToken], threshold: f64) -> Option<(f64, f64, usize)> {
    let scored: Vec<&LogprobToken> = tokens.iter().filter(|t| scored(t)).collect();
    if scored.is_empty() {
        return None;
    }
    let n = crate::data::parts::fl(scored.len());
    let mean_p = scored.iter().map(|t| t.probability()).sum::<f64>() / n;
    let mean_lp = scored.iter().map(|t| t.logprob).sum::<f64>() / n;
    let under = scored.iter().filter(|t| t.probability() < threshold).count();
    Some((mean_p, (-mean_lp).exp(), under))
}

/// How many of `tokens` have no logprob.
#[must_use]
pub fn logprob_unscored(tokens: &[LogprobToken]) -> usize {
    tokens.iter().filter(|t| !scored(t)).count()
}

/// The alternatives at a token, most likely first, without the chosen one.
fn alternatives(t: &LogprobToken) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = t.top.iter().filter(|(k, _)| *k != t.token).cloned().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

fn spoken(t: &LogprobToken) -> String {
    let alts: Vec<String> = alternatives(t)
        .iter()
        .map(|(k, lp)| format!("{} {}", k.trim(), percent(prob(*lp))))
        .collect();
    let head = format!("{}, {}", t.token.trim(), chance(t));
    if alts.is_empty() {
        format!("{head}.")
    } else {
        format!("{head}. Alternatives: {}.", alts.join(", "))
    }
}

/// A logprob view.
#[must_use]
pub fn logprob_view<M>(props: impl IntoValue<LogprobViewProps, M>) -> Element {
    let source: Value<LogprobViewProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&source));
        let active: Signal<Option<usize>> = Signal::new(gui::untracked(|| data.with(|p| p.default_active_index)));
        let said = Signal::new(String::new());
        let count = Computed::new(move || data.with(|p| p.tokens.len()));
        // A token past the end (the reply was replaced) closes the card.
        let shown_at = Computed::new(move || active.get().filter(|i| *i < count.get()));
        let go = move |i: usize| {
            active.set(Some(i));
            said.set(data.with_untracked(|p| p.tokens.get(i).map(spoken).unwrap_or_default()));
        };
        div()
            .named("logprob-view")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .padding(14.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(
                show(
                    move || count.get() == 0,
                    move || {
                        text_bound(move || {
                            if data.with(|p| p.status) == LogprobStatus::Streaming {
                                "Waiting for tokens…".to_owned()
                            } else {
                                "No log probabilities.".to_owned()
                            }
                        })
                        .named("logprob-view-empty")
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                    },
                )
                .or_else(move || {
                    div()
                        .named("logprob-view-reply")
                        .role(Role::ListBox)
                        .aria_label("Reply tokens")
                        .focusable()
                        .max_height(move || data.with(|p| p.max_height))
                        .overflow_y(Overflow::Scroll)
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .align_items(Align::Baseline)
                        .line_height(1.8)
                        .radius(move || c.get().radius.sm)
                        .on_key_down(move |ev| {
                            let n = count.get_untracked();
                            if n == 0 {
                                return false;
                            }
                            let at = shown_at.get_untracked();
                            let to = if ev.is(NamedKey::ArrowRight) {
                                at.map_or(0, |i| i.saturating_add(1).min(n.saturating_sub(1)))
                            } else if ev.is(NamedKey::ArrowLeft) {
                                at.map_or(0, |i| i.saturating_sub(1))
                            } else if ev.is(NamedKey::Home) {
                                0
                            } else if ev.is(NamedKey::End) {
                                n.saturating_sub(1)
                            } else if ev.is(NamedKey::Escape) && at.is_some() {
                                active.set(None);
                                return true;
                            } else {
                                return false;
                            };
                            go(to);
                            true
                        })
                        .child(each(
                            move || (0..count.get()).collect::<Vec<_>>(),
                            |i| *i,
                            move |row| token_view(c, data, active, shown_at, row.key()),
                        ))
                        .child(show(
                            move || data.with(|p| p.status) == LogprobStatus::Streaming,
                            move || {
                                div()
                                    .named("logprob-view-caret")
                                    .aria_hidden(true)
                                    .width(2.0)
                                    .height(16.0)
                                    .margin_left(1.0)
                                    .background(move || c.get().fg)
                            },
                        ))
                })
                .into_element(),
            )
            .child(show(move || shown_at.get().is_some(), move || card(c, data, shown_at)))
            .child(
                text_bound(move || said.get())
                    .named("logprob-view-announce")
                    .role(Role::Status)
                    .aria_live(gui::Live::Polite)
                    .position(Position::Absolute)
                    .size(1.0)
                    .overflow(Overflow::Hidden)
                    .opacity(0.0),
            )
            .child(show(
                move || !data.with(|p| p.hide_summary) && count.get() > 0,
                move || summary(c, data),
            ))
            .into_element()
    })
    .into_element()
}

fn token_view(
    c: ChatcnHandle,
    data: Computed<LogprobViewProps>,
    active: Signal<Option<usize>>,
    shown_at: Computed<Option<usize>>,
    i: usize,
) -> Div {
    let tok = Computed::new(move || data.with(|p| p.tokens.get(i).cloned()).unwrap_or_default());
    // A token without a logprob is neither tinted nor underlined: there is no chance to mark.
    let p = Computed::new(move || tok.with(|t| if scored(t) { t.probability() } else { 1.0 }));
    let under = move || p.get() < data.with(|d| d.threshold);
    let on = move || shown_at.get() == Some(i);
    div()
        .named("logprob-view-token")
        .role(Role::ListBoxOption)
        .aria_label(move || Some(tok.with(|t| format!("{}, {}", t.token.trim(), chance(t)))))
        .aria_selected(move || Some(on()))
        .radius(3.0)
        .border(1.0)
        .border_color(move || if on() { c.get().fg } else { gui::Color::TRANSPARENT })
        .background(move || {
            let amber = c.get().status.amber.fg;
            match step_of(p.get()) {
                0 => gui::Color::TRANSPARENT,
                1 => amber.opacity(0.14),
                2 => amber.opacity(0.26),
                3 => amber.opacity(0.4),
                _ => amber.opacity(0.56),
            }
        })
        .on_hover(move |is| {
            if is {
                active.set(Some(i));
            }
        })
        .on_click(move |_| active.set(Some(i)))
        .child(
            text_bound(move || tok.with(|t| t.token.replace('\n', "↵")))
                .text_size(14.0)
                .underline(under)
                .text_color(move || c.get().fg),
        )
}

fn card(c: ChatcnHandle, data: Computed<LogprobViewProps>, shown_at: Computed<Option<usize>>) -> Div {
    let tok = Computed::new(move || {
        shown_at
            .get()
            .and_then(|i| data.with(|p| p.tokens.get(i).cloned()))
            .unwrap_or_default()
    });
    let alts = Computed::new(move || tok.with(alternatives));
    div()
        .named("logprob-view-card")
        .role(Role::Group)
        .aria_label(move || Some(format!("Alternatives at “{}”", tok.with(|t| t.token.trim().to_owned()))))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .padding(10.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().surface)
        .child(
            div()
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .child(
                    text_bound(move || tok.with(|t| format!("“{}”", t.token)))
                        .named("logprob-view-card-token")
                        .text_size(13.0)
                        .font_family(move || c.mono())
                        .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(move || tok.with(chance))
                        .named("logprob-view-card-chance")
                        .text_size(13.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg),
                ),
        )
        .child(
            show(
                move || alts.with(Vec::is_empty),
                move || {
                    text("No alternatives returned.")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                },
            )
            .or_else(move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(3.0)
                    .child(each(
                        move || (0..alts.with(Vec::len)).collect::<Vec<_>>(),
                        |i| *i,
                        move |row| {
                            let k = row.key();
                            let alt = Computed::new(move || alts.with(|a| a.get(k).cloned()).unwrap_or_default());
                            div()
                                .named("logprob-view-alternative")
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .child(
                                    text_bound(move || alt.with(|a| a.0.clone()))
                                        .width(120.0)
                                        .text_size(12.5)
                                        .font_family(move || c.mono())
                                        .text_color(move || c.get().fg_muted),
                                )
                                .child(
                                    div()
                                        .flex_grow(1.0)
                                        .height(6.0)
                                        .radius(3.0)
                                        .background(move || c.get().fill)
                                        .child(
                                            div()
                                                .height(6.0)
                                                .radius(3.0)
                                                .width(move || {
                                                    pct(crate::data::parts::px32(prob(alt.with(|a| a.1)) * 100.0))
                                                })
                                                .background(move || c.get().fg_subtle),
                                        ),
                                )
                                .child(
                                    text_bound(move || percent(prob(alt.with(|a| a.1))))
                                        .width(40.0)
                                        .text_align(TextAlign::Right)
                                        .text_size(12.0)
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg_muted),
                                )
                        },
                    ))
            }),
        )
}

fn summary(c: ChatcnHandle, data: Computed<LogprobViewProps>) -> Div {
    let swatch = move |label: &'static str, step: u8| {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(4.0)
            .child(
                div()
                    .aria_hidden(true)
                    .size(10.0)
                    .radius(2.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .background(move || {
                        let amber = c.get().status.amber.fg;
                        match step {
                            0 => gui::Color::TRANSPARENT,
                            1 => amber.opacity(0.14),
                            2 => amber.opacity(0.26),
                            3 => amber.opacity(0.4),
                            _ => amber.opacity(0.56),
                        }
                    }),
            )
            .child(text(label).text_size(11.5).text_color(move || c.get().fg_subtle))
    };
    div()
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(12.0)
        .child(
            text_bound(move || {
                data.with(|p| {
                    if p.status == LogprobStatus::Streaming {
                        "Averages wait for the end of the reply.".to_owned()
                    } else {
                        let unscored = logprob_unscored(&p.tokens);
                        let mut s =
                            logprob_summary(&p.tokens, p.threshold).map_or_else(String::new, |(mean, ppl, under)| {
                                format!(
                                    "Mean {} · Perplexity {ppl:.2} · {under} of {} under {}",
                                    percent(mean),
                                    p.tokens.len().saturating_sub(unscored),
                                    percent(p.threshold)
                                )
                            });
                        if unscored > 0 {
                            if !s.is_empty() {
                                s.push_str(" · ");
                            }
                            let noun = if unscored == 1 { "token" } else { "tokens" };
                            s.push_str(&format!("{unscored} {noun} without a logprob"));
                        }
                        s
                    }
                })
            })
            .named("logprob-view-summary")
            .text_size(12.0)
            .tabular_nums(true)
            .text_color(move || c.get().fg_muted),
        )
        .child(div().flex_grow(1.0))
        .child(
            div()
                .named("logprob-view-legend")
                .display(Display::Flex)
                .gap(8.0)
                .child(swatch("90%+", 0))
                .child(swatch("70%", 1))
                .child(swatch("50%", 2))
                .child(swatch("30%", 3))
                .child(swatch("less", 4)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_gives_mean_perplexity_and_count_under_the_threshold() {
        let t = vec![LogprobToken::new("a", 0.0), LogprobToken::new("b", 0.5_f64.ln())];
        let (mean, ppl, under) = logprob_summary(&t, 0.6).unwrap_or_default();
        assert!((mean - 0.75).abs() < 1e-12);
        assert!((ppl - 2.0_f64.sqrt()).abs() < 1e-12);
        assert_eq!(under, 1);
        assert_eq!(logprob_summary(&[], 0.5), None);
        assert_eq!((step_of(0.95), step_of(0.6), step_of(0.1)), (0, 2, 4));
    }
}
