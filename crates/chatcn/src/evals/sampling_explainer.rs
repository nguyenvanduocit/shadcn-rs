//! Sampling explainer: the next token's chances as bars that reshape as temperature and top P change. A tick marks
//! where each bar started at temperature 1; tokens top P removes sit below a marked line, struck through, with the
//! word Cut. The sentence above the bars says what the settings do in plain words, and Sample draws real tokens from
//! the current shape with a fixed seed, so the same settings draw the same tokens.
//!
//! [`sample_distribution`] and [`entropy_bits`] work on their own for other views; top K is supported there.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, Orientation, button, slider};

use crate::data::parts::{now, px32};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A candidate next token.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SamplingCandidate {
    /// The token, with its leading space when it has one.
    pub token: String,
    /// Its logit.
    pub logit: f64,
}

impl SamplingCandidate {
    /// `token` at `logit`.
    #[must_use]
    pub fn new(token: impl Into<String>, logit: f64) -> Self {
        Self {
            token: token.into(),
            logit,
        }
    }
}

/// Temperature and top P.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SamplingValue {
    /// 0 to 2.
    pub temperature: f64,
    /// 0 to 1.
    pub top_p: f64,
}

impl Default for SamplingValue {
    fn default() -> Self {
        Self {
            temperature: 1.0,
            top_p: 1.0,
        }
    }
}

impl SamplingValue {
    /// `temperature` and `top_p`, clamped to their ranges.
    #[must_use]
    pub fn new(temperature: f64, top_p: f64) -> Self {
        Self {
            temperature: clamp(temperature, 0.0, 2.0, 1.0),
            top_p: clamp(top_p, 0.0, 1.0, 1.0),
        }
    }
}

/// The one clamp every input path goes through.
fn clamp(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if v.is_finite() { v.clamp(lo, hi) } else { fallback }
}

/// One candidate's chance after sampling settings.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SampledChance {
    /// The chance now, 0 to 1 (0 when cut).
    pub p: f64,
    /// The chance at temperature 1 with nothing cut.
    pub base: f64,
    /// Removed by top P or top K.
    pub cut: bool,
}

fn softmax(logits: &[f64], temperature: f64) -> Vec<f64> {
    if logits.is_empty() {
        return Vec::new();
    }
    // A NaN or `-inf` logit has no chance; `+inf` ones share all of it. One bad logit never turns every chance NaN.
    let sure = |l: &f64| l.is_infinite() && l.is_sign_positive();
    let certain = logits.iter().filter(|l| sure(l)).count();
    if certain > 0 {
        let share = 1.0 / crate::data::parts::fl(certain);
        return logits.iter().map(|l| if sure(l) { share } else { 0.0 }).collect();
    }
    let top = logits
        .iter()
        .copied()
        .filter(|l| l.is_finite())
        .fold(f64::NEG_INFINITY, f64::max);
    if !top.is_finite() {
        return vec![0.0; logits.len()];
    }
    if temperature <= 1e-6 {
        // Greedy: the first highest takes everything.
        let at = logits.iter().position(|l| *l >= top).unwrap_or(0);
        return (0..logits.len()).map(|i| if i == at { 1.0 } else { 0.0 }).collect();
    }
    let e: Vec<f64> = logits
        .iter()
        .map(|l| {
            if l.is_finite() {
                ((l - top) / temperature).exp()
            } else {
                0.0
            }
        })
        .collect();
    let sum: f64 = e.iter().sum();
    e.iter().map(|x| x / sum).collect()
}

/// The chances of `candidates` (in their order) at `temperature`, keeping the most likely tokens whose chances
/// reach `top_p` (the one that crosses it included) and at most `top_k` of them, renormalised.
#[must_use]
pub fn sample_distribution(
    candidates: &[SamplingCandidate],
    temperature: f64,
    top_p: f64,
    top_k: Option<usize>,
) -> Vec<SampledChance> {
    let logits: Vec<f64> = candidates.iter().map(|c| c.logit).collect();
    let base = softmax(&logits, 1.0);
    let now = softmax(&logits, clamp(temperature, 0.0, 2.0, 1.0));
    let mut order: Vec<usize> = (0..now.len()).collect();
    order.sort_by(|a, b| {
        now.get(*b)
            .copied()
            .unwrap_or(0.0)
            .total_cmp(&now.get(*a).copied().unwrap_or(0.0))
    });
    let top_p = clamp(top_p, 0.0, 1.0, 1.0);
    let mut kept = vec![false; now.len()];
    let mut acc = 0.0;
    for (rank, i) in order.iter().enumerate() {
        if top_k.is_some_and(|k| rank >= k.max(1)) {
            break;
        }
        if let Some(slot) = kept.get_mut(*i) {
            *slot = true;
        }
        acc += now.get(*i).copied().unwrap_or(0.0);
        if acc >= top_p - 1e-12 {
            break;
        }
    }
    let sum: f64 = now.iter().zip(&kept).filter(|(_, k)| **k).map(|(p, _)| p).sum();
    now.iter()
        .zip(&kept)
        .zip(&base)
        .map(|((p, k), b)| SampledChance {
            p: if *k && sum > 0.0 { p / sum } else { 0.0 },
            base: *b,
            cut: !*k,
        })
        .collect()
}

/// The entropy of `probs` in bits.
#[must_use]
pub fn entropy_bits(probs: &[f64]) -> f64 {
    probs.iter().filter(|p| **p > 0.0).map(|p| -p * p.log2()).sum()
}

/// `n` draws from `chances` with `seed`: the same arguments give the same draws.
fn draw(chances: &[SampledChance], n: usize, seed: u64) -> Vec<usize> {
    let mut state = seed ^ 0x9e37_79b9_7f4a_7c15;
    let mut next = move || {
        // splitmix64: a pure function of the seed, so a replay draws the same.
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    (0..n)
        .map(|_| {
            #[expect(
                clippy::cast_precision_loss,
                clippy::as_conversions,
                reason = "53 random bits make a uniform in [0, 1)"
            )]
            let u = (next() >> 11) as f64 / (1_u64 << 53) as f64;
            let mut acc = 0.0;
            let mut pick = chances.iter().rposition(|c| c.p > 0.0).unwrap_or(0);
            for (i, c) in chances.iter().enumerate() {
                acc += c.p;
                if c.p > 0.0 && u < acc {
                    pick = i;
                    break;
                }
            }
            pick
        })
        .collect()
}

/// A sampling explainer's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SamplingExplainerProps {
    /// The text before the next token.
    pub context: String,
    /// The candidates; five to ten read best.
    pub candidates: Vec<SamplingCandidate>,
    /// The settings, controlled; `None` lets the element keep them.
    pub value: Option<SamplingValue>,
    /// The first settings when the element keeps them.
    pub default_value: SamplingValue,
    /// Told each change.
    pub on_value_change: Option<Callback<SamplingValue>>,
    /// Samples per press. Default 20.
    pub draws: usize,
    /// Default 7.
    pub seed: u64,
    /// Locks the controls for a fixed figure.
    pub disabled: bool,
}

impl Default for SamplingExplainerProps {
    fn default() -> Self {
        Self {
            context: String::new(),
            candidates: Vec::new(),
            value: None,
            default_value: SamplingValue::default(),
            on_value_change: None,
            draws: 20,
            seed: 7,
            disabled: false,
        }
    }
}

impl SamplingExplainerProps {
    /// The next token after `context` among `candidates`.
    #[must_use]
    pub fn new(context: impl Into<String>, candidates: Vec<SamplingCandidate>) -> Self {
        Self {
            context: context.into(),
            candidates,
            ..Self::default()
        }
    }
    setters!(value: Option<SamplingValue>, default_value: SamplingValue, draws: usize, seed: u64, disabled: bool);

    /// Tell `f` each change.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(SamplingValue) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }
}

/// A token as shown: its leading space as a dot so it is seen.
fn shown(token: &str) -> String {
    token.replace(' ', "·")
}

fn sentence(p: &SamplingExplainerProps, v: SamplingValue, chances: &[SampledChance]) -> String {
    let kept = chances.iter().filter(|c| !c.cut).count();
    let best = chances
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.p.total_cmp(&b.1.p))
        .and_then(|(i, c)| p.candidates.get(i).map(|k| (k.token.trim().to_owned(), c.p)));
    let Some((tok, share)) = best else {
        return "No candidates.".to_owned();
    };
    if v.temperature <= 1e-6 {
        return format!("Temperature 0 always picks “{tok}”.");
    }
    let heat = if v.temperature < 0.95 {
        format!("Temperature {:.1} sharpens the odds", v.temperature)
    } else if v.temperature > 1.05 {
        format!("Temperature {:.1} flattens the odds", v.temperature)
    } else {
        "Temperature 1 keeps the model's own odds".to_owned()
    };
    let cut = if kept < chances.len() {
        format!("; top P {:.2} keeps {kept} of {} tokens", v.top_p, chances.len())
    } else {
        String::new()
    };
    format!("{heat}: “{tok}” has {:.0}%{cut}.", share * 100.0)
}

/// A sampling explainer.
#[must_use]
pub fn sampling_explainer<M>(props: impl IntoValue<SamplingExplainerProps, M>) -> Element {
    let source: Value<SamplingExplainerProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let local = Signal::new(gui::untracked(|| data.with(|p| p.default_value)));
        let value = Computed::new(move || data.with(|p| p.value).unwrap_or_else(|| local.get()));
        let chances = Computed::new(move || {
            let v = value.get();
            data.with(|p| sample_distribution(&p.candidates, v.temperature, v.top_p, None))
        });
        // Every press draws anew from the same seed sequence; the settings changing clears the draws.
        let presses = Signal::new(0_u64);
        let draws: Signal<Vec<usize>> = Signal::new(Vec::new());
        let _ = gui::watch(move || value.get(), move |_, _| draws.set(Vec::new()));
        let s1 = source;
        let set = move |v: SamplingValue| {
            let p = now(&s1);
            if p.value.is_none() {
                local.set(v);
            }
            if let Some(f) = p.on_value_change {
                let _ = f.call(v);
            }
        };
        let sample = move || {
            let k = presses.get_untracked();
            presses.set(k.wrapping_add(1));
            let (n, seed) = data.with_untracked(|p| (p.draws.max(1), p.seed));
            draws.set(draw(&chances.get_untracked(), n, seed.wrapping_add(k)));
        };
        div()
            .named("sampling-explainer")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(14.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(
                text_bound(move || data.with(|p| format!("{} …", p.context)))
                    .named("sampling-explainer-context")
                    .text_size(14.0)
                    .font_family(move || c.mono())
                    .text_color(move || c.get().fg),
            )
            .child(
                text_bound(move || data.with(|p| sentence(p, value.get(), &chances.get())))
                    .named("sampling-explainer-sentence")
                    .text_size(12.5)
                    .text_color(move || c.get().fg_muted),
            )
            .child(controls(c, data, value, set))
            .child(bars(c, data, chances))
            .child(samples(c, data, chances, draws, sample))
            .into_element()
    })
    .into_element()
}

fn controls(
    c: ChatcnHandle,
    data: Computed<SamplingExplainerProps>,
    value: Computed<SamplingValue>,
    set: impl Fn(SamplingValue) + Clone + 'static,
) -> Div {
    let one = move |label: &'static str, name: &'static str, hi: f64, step: f64, is_temp: bool| {
        let set = set.clone();
        let read = move || {
            let v = value.get();
            if is_temp { v.temperature } else { v.top_p }
        };
        let positions = Signal::new(vec![gui::untracked(read)]);
        let _ = gui::watch(read, move |p: &f64, _| {
            if positions.with_untracked(|v| v.first().is_none_or(|x| (x - p).abs() > 1e-9)) {
                positions.set(vec![*p]);
            }
        });
        div()
            .role(Role::Group)
            .aria_label(move || Some(format!("{label} {:.2}", read())))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(6.0)
            .flex_grow(1.0)
            .flex_basis(0.0)
            .child(
                div()
                    .display(Display::Flex)
                    .justify_content(Justify::Between)
                    .child(text(label).text_size(12.5).text_color(move || c.get().fg))
                    .child(
                        text_bound(move || format!("{:.2}", read()))
                            .named(name)
                            .text_size(12.5)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_muted),
                    ),
            )
            .child(
                slider(Orientation::Horizontal)
                    .named("sampling-explainer-slider")
                    .model(positions)
                    .min(0.0)
                    .max(hi)
                    .step(step)
                    .disabled(move || data.with(|p| p.disabled))
                    .on_change(move |v: Vec<f64>| {
                        if let Some(x) = v.first() {
                            let now = value.get_untracked();
                            set(if is_temp {
                                SamplingValue::new(*x, now.top_p)
                            } else {
                                SamplingValue::new(now.temperature, *x)
                            });
                        }
                    }),
            )
    };
    div()
        .display(Display::Flex)
        .gap(20.0)
        .child(one("Temperature", "sampling-explainer-temperature", 2.0, 0.05, true))
        .child(one("Top P", "sampling-explainer-top-p", 1.0, 0.01, false))
}

fn bars(c: ChatcnHandle, data: Computed<SamplingExplainerProps>, chances: Computed<Vec<SampledChance>>) -> Div {
    // Kept tokens first by chance, then the cut ones under the line.
    let order = Computed::new(move || {
        chances.with(|ch| {
            let mut idx: Vec<usize> = (0..ch.len()).collect();
            idx.sort_by(|a, b| {
                let (x, y) = (ch.get(*a), ch.get(*b));
                let cut = |v: Option<&SampledChance>| v.is_some_and(|c| c.cut);
                let base = |v: Option<&SampledChance>| v.map_or(0.0, |c| c.base);
                cut(x).cmp(&cut(y)).then(base(y).total_cmp(&base(x)))
            });
            idx
        })
    });
    let first_cut = Computed::new(move || {
        order.with(|o| chances.with(|ch| o.iter().position(|i| ch.get(*i).is_some_and(|c| c.cut))))
    });
    div()
        .named("sampling-explainer-bars")
        .role(Role::List)
        .aria_label("Next token chances")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .child(each(
            move || order.get(),
            |i| *i,
            move |row| {
                let i = row.key();
                let ch = Computed::new(move || {
                    chances.with(|v| v.get(i).copied()).unwrap_or(SampledChance {
                        p: 0.0,
                        base: 0.0,
                        cut: true,
                    })
                });
                let token = move || data.with(|p| p.candidates.get(i).map(|k| k.token.clone()).unwrap_or_default());
                let rank = move || order.with(|o| o.iter().position(|x| *x == i));
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(show(
                        move || first_cut.get().is_some() && rank() == first_cut.get(),
                        move || {
                            div()
                                .named("sampling-explainer-cut-line")
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .padding_y(4.0)
                                .child(
                                    div()
                                        .flex_grow(1.0)
                                        .height(1.0)
                                        .background(move || c.get().status.red.fg.opacity(0.6)),
                                )
                                .child(
                                    text("Top P cut")
                                        .text_size(11.0)
                                        .text_color(move || c.get().status.red.fg),
                                )
                                .child(
                                    div()
                                        .flex_grow(1.0)
                                        .height(1.0)
                                        .background(move || c.get().status.red.fg.opacity(0.6)),
                                )
                        },
                    ))
                    .child(
                        div()
                            .named("sampling-explainer-bar")
                            .role(Role::ListItem)
                            .aria_label(move || {
                                let c = ch.get();
                                Some(if c.cut {
                                    format!("{}: Cut", token())
                                } else {
                                    format!("{}: {:.1}%", token(), c.p * 100.0)
                                })
                            })
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(10.0)
                            .child(
                                text_bound(move || shown(&token()))
                                    .width(110.0)
                                    .flex_shrink(0.0)
                                    .line_clamp(1)
                                    .text_size(13.0)
                                    .font_family(move || c.mono())
                                    .line_through(move || ch.get().cut)
                                    .text_color(move || if ch.get().cut { c.get().fg_subtle } else { c.get().fg }),
                            )
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .position(Position::Relative)
                                    .flex_grow(1.0)
                                    .height(14.0)
                                    .radius(4.0)
                                    .background(move || c.get().fill)
                                    .child(
                                        div()
                                            .height(14.0)
                                            .radius(4.0)
                                            .width(move || pct(px32(ch.get().p.clamp(0.0, 1.0) * 100.0)))
                                            .background(move || c.get().primary)
                                            .transition(Properties::WIDTH)
                                            .duration_ms(crate::motion::FAST * 1000.0),
                                    )
                                    .child(
                                        // Where it started at temperature 1.
                                        div()
                                            .named("sampling-explainer-tick")
                                            .position(Position::Absolute)
                                            .top(-2.0)
                                            .bottom(-2.0)
                                            .width(2.0)
                                            .left(move || pct(px32(ch.get().base.clamp(0.0, 1.0) * 100.0)))
                                            .background(move || c.get().fg),
                                    ),
                            )
                            .child(
                                text_bound(move || {
                                    let v = ch.get();
                                    if v.cut {
                                        "Cut".to_owned()
                                    } else {
                                        format!("{:.1}%", v.p * 100.0)
                                    }
                                })
                                .width(52.0)
                                .text_align(TextAlign::Right)
                                .text_size(12.5)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                            ),
                    )
            },
        ))
}

fn samples(
    c: ChatcnHandle,
    data: Computed<SamplingExplainerProps>,
    chances: Computed<Vec<SampledChance>>,
    draws: Signal<Vec<usize>>,
    sample: impl Fn() + 'static,
) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("sampling-explainer-sample")
                        .child(icon(Icon::RefreshCw).aria_hidden(true))
                        .child(text_bound(move || format!("Sample {}", data.with(|p| p.draws.max(1)))))
                        .on_click(move |_| sample()),
                )
                .child(
                    text_bound(move || {
                        let bits = chances.with(|v| entropy_bits(&v.iter().map(|c| c.p).collect::<Vec<_>>()));
                        format!("Entropy {bits:.2} bits")
                    })
                    .named("sampling-explainer-entropy")
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            text_bound(move || {
                draws.with(|d| {
                    if d.is_empty() {
                        String::new()
                    } else {
                        let words: Vec<String> = d
                            .iter()
                            .map(|i| {
                                data.with(|p| {
                                    p.candidates
                                        .get(*i)
                                        .map(|k| k.token.trim().to_owned())
                                        .unwrap_or_default()
                                })
                            })
                            .collect();
                        let n = |t: &str| words.iter().filter(|w| *w == t).count();
                        let mut tally: Vec<(String, usize)> = Vec::new();
                        for w in &words {
                            if !tally.iter().any(|(x, _)| x == w) {
                                tally.push((w.clone(), n(w)));
                            }
                        }
                        tally.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                        let summary: Vec<String> = tally.iter().map(|(w, k)| format!("{w} ×{k}")).collect();
                        format!("Drew {}: {}", words.len(), summary.join(", "))
                    }
                })
            })
            .named("sampling-explainer-samples")
            .role(Role::Status)
            .aria_live(gui::Live::Polite)
            .text_size(12.5)
            .text_color(move || c.get().fg),
        )
        .child(show(
            move || draws.with(|d| !d.is_empty()),
            move || {
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(4.0)
                    .aria_hidden(true)
                    .child(each(
                        move || draws.with(|d| (0..d.len()).collect::<Vec<_>>()),
                        |i| *i,
                        move |row| {
                            let at = row.key();
                            div()
                                .padding_x(6.0)
                                .height(22.0)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .radius(move || c.get().radius.sm)
                                .background(move || c.get().fill)
                                .child(
                                    text_bound(move || {
                                        draws.with(|d| d.get(at).copied()).map_or_else(String::new, |i| {
                                            data.with(|p| {
                                                p.candidates.get(i).map(|k| shown(&k.token)).unwrap_or_default()
                                            })
                                        })
                                    })
                                    .text_size(12.0)
                                    .font_family(move || c.mono())
                                    .text_color(move || c.get().fg),
                                )
                        },
                    ))
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cands() -> Vec<SamplingCandidate> {
        vec![
            SamplingCandidate::new(" Canberra", 8.2),
            SamplingCandidate::new(" Sydney", 6.1),
            SamplingCandidate::new(" Melbourne", 4.0),
        ]
    }

    #[test]
    fn temperature_reshapes_and_top_p_cuts_then_renormalises() {
        let at1 = sample_distribution(&cands(), 1.0, 1.0, None);
        let sum: f64 = at1.iter().map(|c| c.p).sum();
        assert!((sum - 1.0).abs() < 1e-9);
        assert!(at1.iter().all(|c| (c.p - c.base).abs() < 1e-12 && !c.cut));
        let greedy = sample_distribution(&cands(), 0.0, 1.0, None);
        assert_eq!(greedy.iter().map(|c| c.p).collect::<Vec<_>>(), vec![1.0, 0.0, 0.0]);
        let cut = sample_distribution(&cands(), 1.0, 0.8, None);
        assert!(!cut.first().is_some_and(|c| c.cut));
        assert!(cut.get(2).is_some_and(|c| c.cut && c.p == 0.0));
        let k1 = sample_distribution(&cands(), 1.5, 1.0, Some(1));
        assert_eq!(k1.first().map(|c| c.p), Some(1.0));
        assert!((entropy_bits(&[0.5, 0.5]) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn draws_repeat_for_the_same_seed_and_never_pick_a_cut_token() {
        let ch = sample_distribution(&cands(), 1.0, 0.8, None);
        let a = draw(&ch, 50, 7);
        assert_eq!(a, draw(&ch, 50, 7));
        assert!(a.iter().all(|i| ch.get(*i).is_some_and(|c| !c.cut)));
    }
}
