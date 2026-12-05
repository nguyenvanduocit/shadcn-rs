//! Strategy, chunk size and overlap with a live preview on a sample document: the chunk sizes as bars against the
//! target, the chunks tinted over the text (as [`super::chunk_inspector`] shows them), the spread in words and the
//! three common mistakes as warnings (chunks above the model input, overlap above 25%, chunks far below target).
//!
//! The preview re-chunks on every slider step with [`chunk_text`], the same function an app runs on its server, so
//! what is shown is what gets indexed. With `applied_value` and `on_apply` a footer says what changed and, given the
//! corpus size and a price, what re-embedding costs.

use std::rc::Rc;

use gui::component::{each, once, show};
use gui::list::ListState;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Element, FocusHandle, Icon, Key, Live, NamedKey, Role, Signal, Toggled, div, text,
    text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, Orientation, button, slider};

use super::chunk_inspector::{Chunk, ChunkTone, chunked_text, hue, lay};
use super::ingest_parts::{col, count, glyph, narrow, panel, percent, quiet, row, wide, widen};
use crate::data::parts::{canvas, fill, rounded, stroke};
use crate::theme::use_chatcn;

/// How text is cut into chunks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ChunkingStrategy {
    /// Sentences up to the size, ending at a paragraph when it can.
    #[default]
    Recursive,
    /// Whole sentences, ignoring paragraphs.
    Sentence,
    /// Sentences up to the size, never across a heading.
    Heading,
    /// Word windows of the exact size.
    Fixed,
}

/// What the form holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ChunkingValue {
    /// How to cut.
    pub strategy: ChunkingStrategy,
    /// Target chunk size in tokens.
    pub size: u32,
    /// Tokens repeated from the chunk before.
    pub overlap: u32,
}

impl Default for ChunkingValue {
    fn default() -> Self {
        Self {
            strategy: ChunkingStrategy::Recursive,
            size: 256,
            overlap: 32,
        }
    }
}

impl ChunkingValue {
    /// A value.
    #[must_use]
    pub const fn new(strategy: ChunkingStrategy, size: u32, overlap: u32) -> Self {
        Self {
            strategy,
            size,
            overlap,
        }
    }
}

/// A strategy's label and description.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChunkingStrategyOption {
    /// The strategy.
    pub strategy: ChunkingStrategy,
    /// Its name.
    pub label: String,
    /// What it does, in a line.
    pub description: String,
}

impl ChunkingStrategyOption {
    /// An option.
    #[must_use]
    pub fn new(strategy: ChunkingStrategy, label: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            strategy,
            label: label.into(),
            description: description.into(),
        }
    }

    /// The four strategies with their default words.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::new(
                ChunkingStrategy::Recursive,
                "Recursive",
                "Sentences up to the size, ending at a paragraph when it can",
            ),
            Self::new(
                ChunkingStrategy::Sentence,
                "Sentence",
                "Whole sentences, ignoring paragraphs",
            ),
            Self::new(ChunkingStrategy::Heading, "By heading", "Never crosses a heading"),
            Self::new(ChunkingStrategy::Fixed, "Fixed", "Word windows of the exact size"),
        ]
    }
}

/// The preview document.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ChunkingSample {
    /// Its title (`refunds.md`).
    pub title: String,
    /// Its text.
    pub text: String,
}

impl ChunkingSample {
    /// A sample.
    #[must_use]
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
        }
    }
}

/// The sliders' size range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChunkingSizeRange {
    /// Smallest size.
    pub min: u32,
    /// Largest size.
    pub max: u32,
    /// Step.
    pub step: u32,
}

impl Default for ChunkingSizeRange {
    fn default() -> Self {
        Self {
            min: 64,
            max: 1_024,
            step: 16,
        }
    }
}

impl ChunkingSizeRange {
    /// A range.
    #[must_use]
    pub const fn new(min: u32, max: u32, step: u32) -> Self {
        Self { min, max, step }
    }

    /// `v` clamped into the range and onto its steps: the one entry point every input path goes through.
    #[must_use]
    pub fn clamp(self, v: u32) -> u32 {
        let (lo, hi) = (self.min.min(self.max), self.max.max(self.min));
        let step = self.step.max(1);
        let v = v.clamp(lo, hi);
        let steps = v
            .saturating_sub(lo)
            .saturating_add(step / 2)
            .checked_div(step)
            .unwrap_or(0);
        let snapped = lo.saturating_add(steps.saturating_mul(step));
        snapped.min(hi)
    }
}

/// Estimated tokens for `chars` characters: a quarter, rounded up.
fn tokens_of(chars: usize) -> u32 {
    u32::try_from(chars.div_ceil(4)).unwrap_or(u32::MAX)
}

/// A unit the packer keeps whole: a sentence or a word, with where it sits.
#[derive(Clone, Copy, Debug)]
struct Unit {
    start: usize,
    end: usize,
    paragraph_end: bool,
    heading: bool,
}

fn units(chars: &[char], words: bool) -> Vec<Unit> {
    let n = chars.len();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line_start = true;
    while i < n {
        // Skip whitespace, noting a paragraph break.
        let mut breaks = 0_usize;
        while i < n && chars.get(i).is_some_and(|c| c.is_whitespace()) {
            if chars.get(i) == Some(&'\n') {
                breaks = breaks.saturating_add(1);
                line_start = true;
            }
            i = i.saturating_add(1);
        }
        if breaks >= 2
            && let Some(last) = out.last_mut()
        {
            let last: &mut Unit = last;
            last.paragraph_end = true;
        }
        if i >= n {
            break;
        }
        let start = i;
        let heading = line_start && chars.get(i) == Some(&'#');
        line_start = false;
        // A word ends before whitespace; a sentence ends after its stop.
        while let Some(&ch) = chars.get(i) {
            if ch == '\n' || (words && ch.is_whitespace()) {
                break;
            }
            i = i.saturating_add(1);
            if !words && matches!(ch, '.' | '!' | '?') && chars.get(i).is_none_or(|c| c.is_whitespace()) {
                break;
            }
        }
        if i > start {
            out.push(Unit {
                start,
                end: i,
                paragraph_end: false,
                heading,
            });
        } else {
            i = i.saturating_add(1);
        }
    }
    if let Some(last) = out.last_mut() {
        last.paragraph_end = true;
    }
    out
}

/// Cut `text` into chunks by `value`. Offsets are characters (Unicode scalar values); each chunk's tokens are the
/// estimate (a quarter of its characters). Overlap starts the next chunk at the first unit that ends inside the
/// last `overlap` tokens of the chunk before. Deterministic; every chunk holds at least one unit, so it always ends.
#[must_use]
pub fn chunk_text(text: &str, value: ChunkingValue) -> Vec<Chunk> {
    let chars: Vec<char> = text.chars().collect();
    let words = value.strategy == ChunkingStrategy::Fixed;
    let units = units(&chars, words);
    let size = value.size.max(1);
    let overlap = value.overlap.min(size.saturating_sub(1));
    let mut out: Vec<Chunk> = Vec::new();
    let mut first = 0_usize;
    while first < units.len() {
        let Some(head) = units.get(first) else { break };
        let start = head.start;
        let mut last = first;
        let mut k = first.saturating_add(1);
        while let Some(u) = units.get(k) {
            let prev = units.get(last).copied().unwrap_or(*head);
            if value.strategy == ChunkingStrategy::Heading && u.heading {
                break;
            }
            if value.strategy == ChunkingStrategy::Recursive
                && prev.paragraph_end
                && tokens_of(prev.end.saturating_sub(start)) >= size.saturating_mul(3) / 5
            {
                break;
            }
            if tokens_of(u.end.saturating_sub(start)) > size {
                break;
            }
            last = k;
            k = k.saturating_add(1);
        }
        let end = units.get(last).map_or(start, |u| u.end);
        let id = format!("chunk-{}", out.len().saturating_add(1));
        out.push(Chunk::new(id, start, end).tokens(Some(tokens_of(end.saturating_sub(start)))));
        if last.saturating_add(1) >= units.len() {
            break;
        }
        // The next chunk starts at the first unit ending in the overlap window, never at or before this one's start.
        let window_start = end.saturating_sub(usize::try_from(overlap).unwrap_or(0).saturating_mul(4));
        let mut next = last.saturating_add(1);
        if overlap > 0 {
            while next > first.saturating_add(1)
                && units
                    .get(next.saturating_sub(1))
                    .is_some_and(|u| u.start >= window_start)
            {
                next = next.saturating_sub(1);
            }
        }
        first = next.max(first.saturating_add(1));
    }
    out
}

/// The spread of a set of chunks: count, mean tokens, smallest and largest, repeated tokens and their share.
fn spread(chunks: &[Chunk]) -> (usize, u64, u32, u32, u64, u64) {
    let n = chunks.len();
    let total: u64 = chunks.iter().map(|c| u64::from(c.token_count())).sum();
    let avg = total.checked_div(u64::try_from(n).unwrap_or(0)).unwrap_or(0);
    let min = chunks.iter().map(Chunk::token_count).min().unwrap_or(0);
    let max = chunks.iter().map(Chunk::token_count).max().unwrap_or(0);
    let repeated: u64 = chunks
        .windows(2)
        .map(|w| match w {
            [a, b] => u64::from(tokens_of(a.end.min(b.end).saturating_sub(a.start.max(b.start)))),
            _ => 0,
        })
        .sum();
    (n, avg, min, max, repeated, percent(wide(repeated), wide(total)))
}

/// The props of the chunking form.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChunkingConfigProps {
    /// The preview document.
    pub sample: ChunkingSample,
    /// The strategies offered.
    pub strategies: Vec<ChunkingStrategyOption>,
    /// The size slider's range.
    pub size_range: ChunkingSizeRange,
    /// The embedding model's input limit in tokens.
    pub token_limit: Option<u32>,
    /// What the index uses now; the footer says what changed.
    pub applied_value: Option<ChunkingValue>,
    /// The apply button's words.
    pub apply_label: String,
    /// Apply is running.
    pub applying: bool,
    /// Tokens in the corpus, to price re-embedding.
    pub corpus_tokens: Option<u64>,
    /// Price per million tokens in cents.
    pub cents_per_million_tokens: Option<u64>,
    /// The price's currency sign.
    pub currency: String,
    /// Grays instead of two hues.
    pub tone: ChunkTone,
    /// Read only.
    pub disabled: bool,
    /// Why it is read only.
    pub disabled_reason: Option<String>,
    /// The preview's height.
    pub height: f32,
    /// Apply the form's value; adds the footer.
    pub on_apply: Option<Callback<ChunkingValue>>,
}

impl Default for ChunkingConfigProps {
    fn default() -> Self {
        Self {
            sample: ChunkingSample::default(),
            strategies: ChunkingStrategyOption::defaults(),
            size_range: ChunkingSizeRange::default(),
            token_limit: None,
            applied_value: None,
            apply_label: "Apply".into(),
            applying: false,
            corpus_tokens: None,
            cents_per_million_tokens: None,
            currency: "$".into(),
            tone: ChunkTone::Color,
            disabled: false,
            disabled_reason: None,
            height: 420.0,
            on_apply: None,
        }
    }
}

impl ChunkingConfigProps {
    setters!(
        sample: ChunkingSample, strategies: Vec<ChunkingStrategyOption>, size_range: ChunkingSizeRange,
        token_limit: Option<u32>, applied_value: Option<ChunkingValue>, apply_label: String, applying: bool,
        corpus_tokens: Option<u64>, cents_per_million_tokens: Option<u64>, currency: String, tone: ChunkTone,
        disabled: bool, disabled_reason: Option<String>, height: f32,
    );

    /// Apply the form's value; adds the footer.
    #[must_use]
    pub fn on_apply(mut self, f: impl Fn(ChunkingValue) + 'static) -> Self {
        self.on_apply = Some(Callback::new(f));
        self
    }
}

/// The chunking form.
#[must_use]
pub struct ChunkingConfig {
    props: Value<ChunkingConfigProps>,
    value: Bind<ChunkingValue>,
}

/// Choose how documents are chunked, with a live preview.
pub fn chunking_config<M>(props: impl IntoValue<ChunkingConfigProps, M>) -> ChunkingConfig {
    ChunkingConfig {
        props: props.into_value(),
        value: Bind::default_value(ChunkingValue::default()),
    }
}

impl ChunkingConfig {
    /// The value is the caller's, both ways.
    pub fn value(mut self, model: impl Into<gui::Model<ChunkingValue>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }
    /// The value starts at `value`, kept by the element.
    pub fn default_value(mut self, value: ChunkingValue) -> Self {
        self.value = self.value.with_default(value);
        self
    }
    /// Hears every change of the value.
    pub fn on_value_change(mut self, f: impl Fn(ChunkingValue) + 'static) -> Self {
        self.value = self.value.on_change(Callback::new(f));
        self
    }
}

/// What changed from `old` to `new`, in words.
fn changes(old: ChunkingValue, new: ChunkingValue, strategies: &[ChunkingStrategyOption]) -> Vec<String> {
    let name = |s: ChunkingStrategy| {
        strategies
            .iter()
            .find(|o| o.strategy == s)
            .map_or_else(|| format!("{s:?}"), |o| o.label.clone())
    };
    let mut out = Vec::new();
    if old.strategy != new.strategy {
        out.push(format!("strategy {} to {}", name(old.strategy), name(new.strategy)));
    }
    if old.size != new.size {
        out.push(format!("size {} to {}", old.size, new.size));
    }
    if old.overlap != new.overlap {
        out.push(format!("overlap {} to {}", old.overlap, new.overlap));
    }
    out
}

/// Cents as money with the currency sign (`$0.03`).
fn money(cents: u64, sign: &str) -> String {
    format!("{sign}{}.{:02}", count(cents / 100), cents % 100)
}

impl IntoElement for ChunkingConfig {
    #[expect(clippy::too_many_lines, reason = "one element's tree, read top to bottom")]
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let live = props.clone();
            let data = Computed::new(move || crate::read(&live));
            let value = once::use_model(value);
            let range = move || data.with(|p| p.size_range);
            // Every input path normalises here: the size onto the range, the overlap below half the size.
            let current = Computed::new(move || {
                let v = value.get().unwrap_or_default();
                let size = range().clamp(v.size);
                ChunkingValue::new(v.strategy, size, v.overlap.min(size / 2))
            });
            let set = move |f: &dyn Fn(&mut ChunkingValue)| {
                if gui::untrack(|| data.with(|p| p.disabled)) {
                    return;
                }
                let mut v = current.get_untracked();
                f(&mut v);
                let r = gui::untrack(range);
                v.size = r.clamp(v.size);
                v.overlap = v.overlap.min(v.size / 2);
                value.set(v);
            };
            let chunks = Computed::new(move || data.with(|p| Rc::new(chunk_text(&p.sample.text, current.get()))));
            let laid = Computed::new(move || data.with(|p| chunks.with(|c| Rc::new(lay(&p.sample.text, c)))));
            let over = move |k: usize| {
                data.with(|p| {
                    p.token_limit
                        .is_some_and(|l| chunks.with(|c| c.get(k).is_some_and(|x| x.token_count() > l)))
                })
            };
            let stats = move || chunks.with(|c| spread(c));
            let warnings = move || {
                let v = current.get();
                let (n, avg, _, max, _, _) = stats();
                let mut out = Vec::new();
                if let Some(l) = data.with(|p| p.token_limit)
                    && (v.size > l || max > l)
                {
                    out.push(format!(
                        "Chunks reach {max} tokens, above the model's {l} token input; the rest is cut off."
                    ));
                }
                if u64::from(v.overlap).saturating_mul(4) > u64::from(v.size) {
                    out.push(format!(
                        "Overlap is {}% of each chunk; above 25% the index stores the same text many times.",
                        percent(f64::from(v.overlap), f64::from(v.size.max(1)))
                    ));
                }
                if n > 1 && avg.saturating_mul(2) < u64::from(v.size) {
                    out.push(format!(
                        "Chunks average {avg} tokens, far below the {} target; the strategy ends them early.",
                        v.size
                    ));
                }
                out
            };
            let disabled = move || data.with(|p| p.disabled);
            // Each row's own focus handle, found by its strategy (the row's key), so arrows reach any row in the
            // order the props hold now.
            // A row is in the registry while it is mounted, and only then.
            let handles: gui::Registry<(ChunkingStrategy, FocusHandle)> = gui::Registry::new();

            // Strategies: a radio group; arrows move between them.
            let strategies = col(4.0)
                .named("chunking-config-strategies")
                .role(Role::RadioGroup)
                .aria_label("Strategy")
                .child(each(
                    move || data.with(|p| p.strategies.clone()),
                    |o| o.strategy,
                    move |r| {
                        let strategy = r.key();
                        let handle = FocusHandle::new();
                        handles.register((strategy, handle));
                        let on = move || current.get().strategy == strategy;
                        let i = Interaction::new();
                        col(2.0)
                            .named("chunking-config-strategy")
                            .interaction(i)
                            .role(Role::RadioButton)
                            .aria_label(move || Some(r.with_item(|o| o.label.clone())))
                            .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
                            .unavailable(disabled)
                            .track_focus(handle)
                            .tab_stop(on)
                            .padding_x(10.0)
                            .padding_y(8.0)
                            .radius(move || c.get().radius.md)
                            .border(1.0)
                            .border_color(move || {
                                if on() {
                                    c.get().border_strong
                                } else {
                                    gui::Color::TRANSPARENT
                                }
                            })
                            .background(move || on().then(|| c.get().surface))
                            .cursor(Cursor::Pointer)
                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                            .on_click(move |_| {
                                set(&|v| v.strategy = strategy);
                            })
                            .on_key_down(move |e| {
                                let step: isize = match e.key {
                                    Key::Named(NamedKey::ArrowDown | NamedKey::ArrowRight) => 1,
                                    Key::Named(NamedKey::ArrowUp | NamedKey::ArrowLeft) => -1,
                                    _ => return false,
                                };
                                let list = gui::untrack(|| {
                                    data.with(|p| p.strategies.iter().map(|o| o.strategy).collect::<Vec<_>>())
                                });
                                let k = list.iter().position(|s| *s == strategy).unwrap_or(0);
                                let len = isize::try_from(list.len()).unwrap_or(1).max(1);
                                let to = usize::try_from(
                                    isize::try_from(k).unwrap_or(0).saturating_add(step).rem_euclid(len),
                                )
                                .unwrap_or(0);
                                if let Some(s) = list.get(to).copied() {
                                    set(&|v| v.strategy = s);
                                    // The newest row of the strategy (a remounted row registers after its old one).
                                    let target = handles
                                        .to_vec_untracked()
                                        .into_iter()
                                        .rev()
                                        .find(|(x, _)| *x == s)
                                        .map(|(_, h)| h);
                                    if let Some(h) = target {
                                        h.focus();
                                    }
                                }
                                true
                            })
                            .child(
                                row(6.0)
                                    .child(
                                        text_bound(move || r.with_item(|o| o.label.clone()))
                                            .font_weight(500)
                                            .flex_grow(1.0),
                                    )
                                    .child(show(on, || glyph(Icon::Check, 13.0))),
                            )
                            .child(quiet(c, move || r.with_item(|o| o.description.clone())))
                    },
                ));

            // Sliders, each a group named with its value.
            let size_model = Signal::new(vec![f64::from(current.get_untracked().size)]);
            let overlap_model = Signal::new(vec![f64::from(current.get_untracked().overlap)]);
            let _sync = gui::watch(
                move || current.get(),
                move |v, _| {
                    if size_model.with_untracked(|m| m.first().copied()) != Some(f64::from(v.size)) {
                        size_model.set(vec![f64::from(v.size)]);
                    }
                    if overlap_model.with_untracked(|m| m.first().copied()) != Some(f64::from(v.overlap)) {
                        overlap_model.set(vec![f64::from(v.overlap)]);
                    }
                },
            );
            let to_u32 = |x: f64| u32::try_from(super::ingest_parts::whole(x)).unwrap_or(u32::MAX);
            let size_slider = col(8.0)
                .named("chunking-config-size")
                .role(Role::Group)
                .aria_label(move || Some(format!("Chunk size, {} tokens", current.get().size)))
                .child(
                    row(8.0)
                        .justify_content(Justify::Between)
                        .child(quiet(c, || "Chunk size".into()).text_size(13.0))
                        .child(
                            text_bound(move || format!("{} tokens", current.get().size))
                                .font_weight(500)
                                .tabular_nums(true),
                        ),
                )
                .child(
                    slider(Orientation::Horizontal)
                        .named("chunking-config-size-slider")
                        .model(size_model)
                        .min(move || f64::from(range().min))
                        .max(move || f64::from(range().max))
                        .step(move || f64::from(range().step.max(1)))
                        .disabled(disabled)
                        .on_change(move |v: Vec<f64>| {
                            if let Some(x) = v.first() {
                                let x = to_u32(*x);
                                set(&|v| v.size = x);
                            }
                        }),
                );
            let overlap_slider = col(8.0)
                .named("chunking-config-overlap")
                .role(Role::Group)
                .aria_label(move || Some(format!("Overlap, {} tokens", current.get().overlap)))
                .child(
                    row(8.0)
                        .child(quiet(c, || "Overlap".into()).text_size(13.0).flex_grow(1.0))
                        .child(quiet(c, move || {
                            let v = current.get();
                            format!("{}%", percent(f64::from(v.overlap), f64::from(v.size.max(1))))
                        }))
                        .child(
                            text_bound(move || format!("{} tokens", current.get().overlap))
                                .font_weight(500)
                                .tabular_nums(true),
                        ),
                )
                .child(
                    slider(Orientation::Horizontal)
                        .named("chunking-config-overlap-slider")
                        .model(overlap_model)
                        .min(0.0)
                        .max(move || f64::from(current.get().size / 2))
                        .step(8.0)
                        .disabled(disabled)
                        .on_change(move |v: Vec<f64>| {
                            if let Some(x) = v.first() {
                                let x = to_u32(*x);
                                set(&|v| v.overlap = x);
                            }
                        }),
                );
            let fact = move |name: &'static str, value: Box<dyn Fn() -> String>| {
                col(2.0)
                    .child(quiet(c, move || name.to_owned()))
                    .child(text_bound(value).tabular_nums(true))
            };
            let numbers = div()
                .named("chunking-config-spread")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .display(Display::Grid)
                .grid_columns(gui::style::Tracks::repeat(2, gui::Track::Fr(1.0)))
                .gap(12.0)
                .child(fact("Chunks", Box::new(move || stats().0.to_string())))
                .child(fact("Average", Box::new(move || format!("{} tokens", stats().1))))
                .child(fact(
                    "Range",
                    Box::new(move || {
                        let (_, _, lo, hi, _, _) = stats();
                        format!("{lo} to {hi}")
                    }),
                ))
                .child(fact(
                    "Repeated",
                    Box::new(move || {
                        let (_, _, _, _, rep, share) = stats();
                        format!("{} ({share}%)", count(rep))
                    }),
                ));

            // Preview: size bars against the target, then the chunked text.
            let bars = div()
                .named("chunking-config-bars")
                .role(Role::Image)
                .aria_label(move || {
                    let (n, _, lo, hi, _, _) = stats();
                    Some(format!(
                        "{n} chunks from {lo} to {hi} tokens against a {} token target",
                        current.get().size
                    ))
                })
                .height(48.0)
                .width(pct(100.0))
                .position(Position::Relative)
                .child(
                    canvas(move || {
                        let t = c.get();
                        let tone = data.with(|p| p.tone);
                        let limit = data.with(|p| p.token_limit);
                        let target = current.get().size.max(1);
                        chunks.with(|cs| {
                            let n = cs.len().max(1);
                            let w = 600.0_f32;
                            let h = 46.0_f32;
                            let top = cs.iter().map(Chunk::token_count).max().unwrap_or(0).max(target);
                            let gap = 2.0;
                            let bw = ((w - gap * narrow(widen(n))) / narrow(widen(n))).max(1.0);
                            let mut out = Vec::new();
                            for (k, ch) in cs.iter().enumerate() {
                                let tk = ch.token_count();
                                let bh = h * narrow(f64::from(tk) / f64::from(top));
                                let x = narrow(widen(k)) * (bw + gap);
                                let color = if limit.is_some_and(|l| tk > l) {
                                    t.status.amber.fg
                                } else {
                                    hue(&t, tone, k)
                                };
                                out.push(fill(rounded(x, h - bh, bw, bh, 2.0), color.opacity(0.8)));
                            }
                            let ty = h - h * narrow(f64::from(target) / f64::from(top));
                            out.push(stroke(
                                gui::Path::builder().move_to(0.0, ty).line_to(w, ty),
                                t.fg_muted,
                                1.0,
                                Some(&[3.0, 3.0]),
                            ));
                            out
                        })
                    })
                    .position(Position::Absolute)
                    .inset(0.0)
                    .aria_hidden(true)
                    .pass_through(),
                );
            let list = ListState::new(64.0);
            let text_view = chunked_text(c, &list, laid, move || data.with(|p| p.tone), || None, over)
                .named("chunking-config-preview")
                .role(Role::Document)
                .aria_label(move || Some(data.with(|p| format!("Preview of {}", p.sample.title))))
                .focusable()
                .height(move || data.with(|p| p.height));

            // Footer: what changed, its price, Reset and Apply. Apply reports a value once, until the value, the
            // applied value or the applying flag changes (a double press is one apply).
            let handlers = props;
            let asked: Signal<Option<ChunkingValue>> = Signal::new(None);
            let _lift = gui::watch(
                move || (current.get(), data.with(|p| (p.applying, p.applied_value))),
                move |_, _| asked.set(None),
            );
            let footer = row(12.0)
                .named("chunking-config-footer")
                .padding_x(16.0)
                .padding_y(10.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(
                    quiet(c, move || {
                        data.with(|p| {
                            let now = current.get();
                            let Some(old) = p.applied_value else {
                                return String::new();
                            };
                            let changed = changes(old, now, &p.strategies);
                            if changed.is_empty() {
                                return "No changes from the applied settings.".into();
                            }
                            let mut s = format!("Changed {}.", changed.join(", "));
                            if let (Some(tokens), Some(cents)) = (p.corpus_tokens, p.cents_per_million_tokens) {
                                let cost = u128::from(tokens).saturating_mul(u128::from(cents)).div_ceil(1_000_000);
                                s.push_str(&format!(
                                    " Re-embedding the corpus costs about {}.",
                                    money(u64::try_from(cost).unwrap_or(u64::MAX), &p.currency)
                                ));
                            }
                            s
                        })
                    })
                    .named("chunking-config-change")
                    .flex_grow(1.0),
                )
                .child(show(
                    move || data.with(|p| p.applied_value.is_some_and(|a| a != current.get()) && !p.disabled),
                    move || {
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .child(text("Reset"))
                            .into_div()
                            .named("chunking-config-reset")
                            .on_click(move |_| {
                                if let Some(a) = gui::untrack(|| data.with(|p| p.applied_value)) {
                                    set(&|v| *v = a);
                                }
                            })
                    },
                ))
                .child(
                    button(ButtonVariant::Default, ButtonSize::Sm)
                        .child(text_bound(move || {
                            if data.with(|p| p.applying) {
                                "Applying…".to_owned()
                            } else {
                                data.with(|p| p.apply_label.clone())
                            }
                        }))
                        .into_div()
                        .named("chunking-config-apply")
                        .unavailable(move || {
                            data.with(|p| {
                                p.disabled
                                    || p.applying
                                    || p.applied_value.is_some_and(|a| a == current.get())
                                    || asked.get() == Some(current.get())
                            })
                        })
                        .on_click(move |_| {
                            let p = gui::untrack(|| crate::read(&handlers));
                            let v = current.get_untracked();
                            if p.disabled
                                || p.applying
                                || p.applied_value == Some(v)
                                || asked.get_untracked() == Some(v)
                            {
                                return;
                            }
                            asked.set(Some(v));
                            if let Some(f) = p.on_apply {
                                let _called = f.call(v);
                            }
                        }),
                );

            panel(c, "chunking-config")
                .role(Role::Region)
                .aria_label("Chunking")
                .radius(move || c.get().radius.xl)
                .background(move || c.get().card)
                .child(
                    row(0.0)
                        .align_items(Align::Stretch)
                        .child(
                            col(16.0)
                                .width(280.0)
                                .flex_shrink(0.0)
                                .padding(16.0)
                                .border_right(1.0)
                                .border_color(move || c.get().border)
                                .child(show(
                                    move || data.with(|p| p.disabled && p.disabled_reason.is_some()),
                                    move || {
                                        row(6.0)
                                            .named("chunking-config-locked")
                                            .text_size(12.0)
                                            .text_color(move || c.get().fg_muted)
                                            .child(glyph(Icon::Info, 13.0))
                                            .child(text_bound(move || {
                                                data.with(|p| p.disabled_reason.clone().unwrap_or_default())
                                            }))
                                    },
                                ))
                                .child(quiet(c, || "Strategy".into()))
                                .child(strategies)
                                .child(size_slider)
                                .child(overlap_slider)
                                .child(numbers)
                                .child(each(warnings, Clone::clone, move |w| {
                                    row(6.0)
                                        .named("chunking-config-warning")
                                        .role(Role::Note)
                                        .align_items(Align::Start)
                                        .text_size(12.0)
                                        .text_color(move || c.get().status.amber.fg)
                                        .child(glyph(Icon::TriangleAlert, 13.0))
                                        .child(text_bound(move || w.item()))
                                })),
                        )
                        .child(
                            col(0.0)
                                .flex_grow(1.0)
                                .flex_basis(0.0)
                                .min_width(0.0)
                                .child(
                                    col(8.0)
                                        .padding(16.0)
                                        .border_bottom(1.0)
                                        .border_color(move || c.get().border)
                                        .child(
                                            row(8.0)
                                                .child(
                                                    quiet(c, move || {
                                                        data.with(|p| format!("Preview · {}", p.sample.title))
                                                    })
                                                    .flex_grow(1.0),
                                                )
                                                .child(
                                                    quiet(c, move || format!("{} chunks", stats().0))
                                                        .named("chunking-config-count"),
                                                ),
                                        )
                                        .child(bars),
                                )
                                .child(text_view),
                        ),
                )
                .child(show(
                    move || data.with(|p| p.on_apply.is_some()),
                    move || footer.clone(),
                ))
        })
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str =
        "# Title\n\nOne two three. Four five six. Seven eight.\n\n## Next\n\nNine ten eleven twelve. Thirteen.";

    #[test]
    fn chunking_covers_the_text_in_order_and_respects_headings_and_sizes() {
        for s in [
            ChunkingStrategy::Recursive,
            ChunkingStrategy::Sentence,
            ChunkingStrategy::Heading,
            ChunkingStrategy::Fixed,
        ] {
            let cs = chunk_text(TEXT, ChunkingValue::new(s, 8, 2));
            assert!(!cs.is_empty(), "{s:?}");
            assert!(
                cs.windows(2).all(|w| matches!(w, [a, b] if b.start > a.start)),
                "{s:?}: starts move on"
            );
            assert_eq!(
                cs.last().map(|c| c.end),
                Some(TEXT.chars().count()),
                "{s:?}: reaches the end"
            );
        }
        let by_heading = chunk_text(TEXT, ChunkingValue::new(ChunkingStrategy::Heading, 1_000, 0));
        let starts: Vec<usize> = by_heading.iter().map(|c| c.start).collect();
        let next = TEXT.find("## Next").unwrap_or(0);
        assert!(starts.contains(&next), "a heading starts a chunk: {starts:?}");
        assert_eq!(ChunkingSizeRange::default().clamp(70), 64);
        assert_eq!(ChunkingSizeRange::default().clamp(73), 80);
        assert_eq!(ChunkingSizeRange::default().clamp(5_000), 1_024);
        assert_eq!(money(3, "$"), "$0.03");
    }
}
