//! How much of an answer its sources back, sentence by sentence. [`grounding_meter`] draws one segment per
//! sentence, as wide as the sentence: supported in solid ink, partly supported in gray, no source hatched red, so
//! the three read apart in grayscale. [`grounded_text`] renders the answer with the same marks: source chips after
//! backed sentences, an underline on partly backed ones, and the words No source after the rest. Give both the same
//! `active` model and pointing at either lights the other.
//!
//! While a verification runs, `checked` counts the sentences done: later ones stay unmarked (their segments are
//! disabled), the one being checked is tinted, and the share waits for the last. Marks fade in over 200 ms as
//! their sentence is checked; nothing animates with reduced motion.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Live, Model, Role, Text, div, span, text, text_bound};

use super::search_parts::{Hatch, overlay};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// How far the sources back a sentence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GroundingSupport {
    /// A source states it.
    #[default]
    Supported,
    /// A source states part of it.
    Partial,
    /// No source states it.
    Unsupported,
}

/// One sentence of the answer.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct GroundedSentence {
    /// The sentence, as written.
    pub text: String,
    /// Its support.
    pub support: GroundingSupport,
    /// The sources that back it (their citation labels, `1`).
    pub sources: Vec<String>,
}

impl GroundedSentence {
    /// A sentence and its support.
    #[must_use]
    pub fn new(text: impl Into<String>, support: GroundingSupport) -> Self {
        Self {
            text: text.into(),
            support,
            sources: Vec::new(),
        }
    }
    setters!(sources: Vec<String>);
}

/// The meter's layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GroundingVariant {
    /// The header, the segments and a legend.
    #[default]
    Full,
    /// One line for a message footer.
    Compact,
}

/// Every string.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct GroundingMeterLabels {
    /// The meter's title.
    pub title: String,
    /// After the share (`70% supported by sources`).
    pub share: String,
    /// Supported.
    pub supported: String,
    /// Partly supported.
    pub partial: String,
    /// No source.
    pub unsupported: String,
    /// While checking, before `n of m`.
    pub checking: String,
    /// A segment's name, before its position (`Sentence`).
    pub sentence: String,
    /// A source chip's name, before its label (`Source`).
    pub source: String,
}

impl Default for GroundingMeterLabels {
    fn default() -> Self {
        Self {
            title: "Grounding".into(),
            share: "supported by sources".into(),
            supported: "Supported".into(),
            partial: "Partly supported".into(),
            unsupported: "No source".into(),
            checking: "Checking".into(),
            sentence: "Sentence".into(),
            source: "Source".into(),
        }
    }
}

impl GroundingMeterLabels {
    fn support(&self, s: GroundingSupport) -> &str {
        match s {
            GroundingSupport::Supported => &self.supported,
            GroundingSupport::Partial => &self.partial,
            GroundingSupport::Unsupported => &self.unsupported,
        }
    }
}

/// The sentences and how far the check has come; shared by the meter and the text.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct GroundingMeterProps {
    /// The answer's sentences.
    pub sentences: Vec<GroundedSentence>,
    /// Sentences checked so far; `None` is all.
    pub checked: Option<usize>,
    /// The meter's layout (the text ignores it).
    pub variant: GroundingVariant,
    /// Every string.
    pub labels: GroundingMeterLabels,
}

impl GroundingMeterProps {
    setters!(
        sentences: Vec<GroundedSentence>, checked: Option<usize>, variant: GroundingVariant,
        labels: GroundingMeterLabels,
    );

    fn done(&self) -> usize {
        self.checked.unwrap_or(self.sentences.len()).min(self.sentences.len())
    }
    fn complete(&self) -> bool {
        self.done() == self.sentences.len()
    }
    fn count(&self, s: GroundingSupport) -> usize {
        self.sentences
            .iter()
            .take(self.done())
            .filter(|x| x.support == s)
            .count()
    }
    /// How sentence `i` shows: `None` before it is checked.
    fn state(&self, i: usize) -> Option<GroundingSupport> {
        (i < self.done())
            .then(|| self.sentences.get(i).map(|s| s.support))
            .flatten()
    }
}

/// The share of the answer its sources back, partial sentences counting half, as a whole percent; `None` with no
/// sentences.
#[must_use]
pub fn grounding_share(sentences: &[GroundedSentence]) -> Option<i64> {
    let backed: f64 = sentences
        .iter()
        .map(|s| match s.support {
            GroundingSupport::Supported => 1.0,
            GroundingSupport::Partial => 0.5,
            GroundingSupport::Unsupported => 0.0,
        })
        .sum();
    super::search_parts::percent(backed, crate::data::parts::fl(sentences.len()))
}

fn summary(p: &GroundingMeterProps) -> String {
    let l = &p.labels;
    if !p.complete() {
        return format!("{} {} of {}", l.checking, p.done().saturating_add(1), p.sentences.len());
    }
    match grounding_share(&p.sentences) {
        Some(n) => format!("{n}% {}", l.share),
        None => format!("0% {}", l.share),
    }
}

fn counts(p: &GroundingMeterProps) -> String {
    let l = &p.labels;
    format!(
        "{} {}, {} {}, {} {}",
        p.count(GroundingSupport::Supported),
        l.supported.to_lowercase(),
        p.count(GroundingSupport::Partial),
        l.partial.to_lowercase(),
        p.count(GroundingSupport::Unsupported),
        l.unsupported.to_lowercase()
    )
}

/// The shared parts of both elements.
struct Shared {
    props: Value<GroundingMeterProps>,
    active: Bind<Option<usize>>,
    on_select: Option<Callback<usize>>,
}

impl Shared {
    fn new(props: Value<GroundingMeterProps>) -> Self {
        Self {
            props,
            active: Bind::default_value(None),
            on_select: None,
        }
    }
}

macro_rules! shared_setters {
    () => {
        /// Bind the highlighted sentence, shared with the other element.
        pub fn active(mut self, model: impl Into<Model<Option<usize>>>) -> Self {
            self.0.active = self.0.active.with_model(model);
            self
        }
        /// Hear the highlighted sentence change.
        pub fn on_active_change(mut self, f: impl Fn(Option<usize>) + 'static) -> Self {
            self.0.active = self.0.active.on_change(f);
            self
        }
        /// A sentence was chosen (scroll the answer to it).
        pub fn on_select(mut self, f: impl Fn(usize) + 'static) -> Self {
            self.0.on_select = Some(Callback::new(f));
            self
        }
    };
}

/// The meter; see [`grounding_meter`].
#[must_use]
pub struct GroundingMeter(Shared);

/// The answer with its marks; see [`grounded_text`].
#[must_use]
pub struct GroundedText(Shared);

/// A meter of how much of an answer its sources back.
pub fn grounding_meter<M>(props: impl IntoValue<GroundingMeterProps, M>) -> GroundingMeter {
    GroundingMeter(Shared::new(props.into_value()))
}

/// The answer, each sentence marked with its support.
pub fn grounded_text<M>(props: impl IntoValue<GroundingMeterProps, M>) -> GroundedText {
    GroundedText(Shared::new(props.into_value()))
}

impl GroundingMeter {
    shared_setters!();
}

impl GroundedText {
    shared_setters!();
}

fn ink(t: &ChatcnTokens, s: Option<GroundingSupport>) -> gui::Color {
    match s {
        Some(GroundingSupport::Supported) => t.fg,
        Some(GroundingSupport::Partial) => t.fg_subtle,
        Some(GroundingSupport::Unsupported) => t.status.red.bg,
        None => t.fill_active,
    }
}

fn swatch(c: ChatcnHandle, s: GroundingSupport) -> Div {
    let d = div()
        .size(8.0)
        .radius(1.5)
        .position(Position::Relative)
        .background(move || Some(ink(&c.get(), Some(s))));
    if s == GroundingSupport::Unsupported {
        d.child(overlay(move || Hatch {
            color: c.get().status.red.fg,
        }))
    } else {
        d
    }
}

impl IntoElement for GroundingMeter {
    fn into_element(self) -> Element {
        let Shared {
            props,
            active,
            on_select,
        } = self.0;
        once::component(move || {
            let data = Computed::new(move || crate::read(&props));
            let c = use_chatcn();
            let active = once::use_model(active.clone());
            let variant = Computed::new(move || data.with(|p| p.variant));
            dynamic_view(
                move || variant.get(),
                move |v: &GroundingVariant| match v {
                    GroundingVariant::Compact => compact(c, data).into_element(),
                    GroundingVariant::Full => full(c, data, active, on_select.clone()).into_element(),
                },
            )
        })
        .into_element()
    }
}

fn segments(
    c: ChatcnHandle,
    data: Computed<GroundingMeterProps>,
    active: Option<once::UseModel<Option<usize>>>,
    select: Option<Callback<usize>>,
    height: f32,
) -> Div {
    div()
        .named("grounding-meter-bar")
        .display(Display::Flex)
        .gap(2.0)
        .width(pct(100.0))
        .child(each(
            move || data.with(|p| (0..p.sentences.len()).collect::<Vec<usize>>()),
            |i| *i,
            move |row| {
                let i = row.key();
                let select = select.clone();
                let it = Interaction::new();
                let state = Computed::new(move || data.with(|p| p.state(i)));
                let checking = Computed::new(move || data.with(|p| !p.complete() && p.done() == i));
                let lit = move || active.is_some_and(|a| a.get().flatten() == Some(i));
                let weight = Computed::new(move || {
                    data.with(|p| {
                        crate::data::parts::px32(crate::data::parts::fl(
                            p.sentences.get(i).map_or(1, |s| s.text.chars().count().max(1)),
                        ))
                    })
                });
                let seg = div()
                    .named("grounding-meter-segment")
                    .interaction(it)
                    .position(Position::Relative)
                    .flex_grow(move || weight.get())
                    .flex_basis(0.0)
                    .height(height)
                    .radius(1.5)
                    .opacity(move || {
                        let dim = active.is_some_and(|a| a.get().flatten().is_some_and(|x| x != i));
                        if dim { 0.45 } else { 1.0 }
                    })
                    .background(move || {
                        let t = c.get();
                        Some(if checking.get() {
                            t.accent.opacity(0.5)
                        } else {
                            ink(&t, state.get())
                        })
                    })
                    .transition(Properties::COLORS | Properties::OPACITY)
                    .duration_ms(crate::motion::DISCLOSE * 1000.0)
                    .ring(move || (it.focus_visible() || lit()).then(|| Ring::new(1.5, c.get().accent)))
                    .child(show(
                        move || state.get() == Some(GroundingSupport::Unsupported),
                        move || {
                            overlay(move || Hatch {
                                color: c.get().status.red.fg,
                            })
                        },
                    ));
                let Some(active) = active else {
                    return seg.aria_hidden(true);
                };
                let set = move |on: bool| {
                    if on {
                        active.set(Some(i));
                    } else if active.get_untracked().flatten() == Some(i) {
                        active.set(None);
                    }
                };
                seg.role(Role::Button)
                    .focusable()
                    .hit_slop(8.0)
                    .cursor(Cursor::Pointer)
                    .disabled(move || state.get().is_none())
                    .aria_label(move || {
                        data.with(|p| {
                            let what = match p.state(i) {
                                Some(s) => p.labels.support(s).to_owned(),
                                None => p.labels.checking.to_lowercase(),
                            };
                            Some(format!(
                                "{} {} of {}, {}",
                                p.labels.sentence,
                                i.saturating_add(1),
                                p.sentences.len(),
                                what
                            ))
                        })
                    })
                    .on_hover(set)
                    .on_click(move |_| {
                        if let Some(select) = &select {
                            let _called = select.call(i);
                        }
                    })
                    .child({
                        // Focus in any modality reads the sentence, as hover does.
                        let _focus = gui::watch(move || it.focused(), move |&on, _| set(on));
                        None::<Div>
                    })
            },
        ))
}

fn full(
    c: ChatcnHandle,
    data: Computed<GroundingMeterProps>,
    active: once::UseModel<Option<usize>>,
    select: Option<Callback<usize>>,
) -> Div {
    div()
        .named("grounding-meter")
        .role(Role::Group)
        .aria_label(move || Some(data.with(|p| p.labels.title.clone())))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .width(pct(100.0))
        .child(
            div()
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .align_items(Align::Baseline)
                .child(
                    text_bound(move || data.with(|p| p.labels.title.clone()))
                        .text_size(13.0)
                        .font_weight(500),
                )
                .child(
                    text_bound(move || data.with(summary))
                        .named("grounding-meter-share")
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_muted),
                ),
        )
        .child(segments(c, data, Some(active), select, 6.0))
        .child(
            div().display(Display::Flex).flex_wrap(true).gap(16.0).children(
                [
                    GroundingSupport::Supported,
                    GroundingSupport::Partial,
                    GroundingSupport::Unsupported,
                ]
                .map(|s| {
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .child(swatch(c, s))
                        .child(
                            text_bound(move || data.with(|p| format!("{} {}", p.labels.support(s), p.count(s))))
                                .text_size(12.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                        )
                }),
            ),
        )
        .child(
            text_bound(move || {
                let i = active.get().flatten();
                data.with(|p| {
                    i.and_then(|i| p.sentences.get(i).map(|s| (i, s)))
                        .map(|(i, s)| {
                            let what = p
                                .state(i)
                                .map_or_else(|| p.labels.checking.clone(), |st| p.labels.support(st).to_owned());
                            format!("{what}: {}", s.text)
                        })
                        .unwrap_or_default()
                })
            })
            .named("grounding-meter-readout")
            .role(Role::Status)
            .aria_live(Live::Polite)
            .text_size(12.0)
            .text_color(move || c.get().fg_subtle),
        )
}

fn compact(c: ChatcnHandle, data: Computed<GroundingMeterProps>) -> Div {
    div()
        .named("grounding-meter")
        .role(Role::Image)
        .aria_label(move || Some(data.with(|p| format!("{}: {}", summary(p), counts(p)))))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .child(
            div()
                .width(96.0)
                .flex_shrink(0.0)
                .child(segments(c, data, None, None, 4.0)),
        )
        .child(
            text_bound(move || data.with(summary))
                .named("grounding-meter-share")
                .aria_hidden(true)
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted),
        )
}

impl IntoElement for GroundedText {
    fn into_element(self) -> Element {
        let Shared {
            props,
            active,
            on_select,
        } = self.0;
        once::component(move || {
            let data = Computed::new(move || crate::read(&props));
            let c = use_chatcn();
            let active = once::use_model(active.clone());
            // The marks are structure (chips come and go), so the paragraph is rebuilt when the sentences or the
            // check's progress change; colours and the highlight are bindings on its spans.
            let shape = Computed::new(move || data.with(|p| (p.sentences.clone(), p.done(), p.labels.clone())));
            dynamic_view(
                move || shape.get(),
                move |(sentences, done, labels): &(Vec<GroundedSentence>, usize, GroundingMeterLabels)| {
                    paragraph(c, active, on_select.clone(), sentences, *done, labels).into_element()
                },
            )
        })
        .into_element()
    }
}

fn chip(c: ChatcnHandle, label: String, name: String, fresh: bool) -> Div {
    let d = div()
        .named("grounded-text-source")
        .role(Role::Note)
        .aria_label(Some(name))
        .margin_x(2.0)
        .min_width(16.0)
        .height(16.0)
        .padding_x(4.0)
        .radius(8.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .background(move || Some(c.get().fill_active))
        .child(
            text(label)
                .aria_hidden(true)
                .text_size(10.0)
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted),
        );
    if fresh {
        d.animation(crate::motion::fade_in(crate::motion::DISCLOSE))
    } else {
        d
    }
}

fn no_source(c: ChatcnHandle, labels: &GroundingMeterLabels, fresh: bool) -> Div {
    let d = div()
        .named("grounded-text-no-source")
        .role(Role::Note)
        .aria_label(Some(labels.unsupported.clone()))
        .margin_x(4.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .child(swatch(c, GroundingSupport::Unsupported))
        .child(
            text(labels.unsupported.clone())
                .aria_hidden(true)
                .text_size(11.0)
                .font_weight(600)
                .text_color(move || c.get().status.red.fg),
        );
    if fresh {
        d.animation(crate::motion::fade_in(crate::motion::DISCLOSE))
    } else {
        d
    }
}

fn paragraph(
    c: ChatcnHandle,
    active: once::UseModel<Option<usize>>,
    select: Option<Callback<usize>>,
    sentences: &[GroundedSentence],
    done: usize,
    labels: &GroundingMeterLabels,
) -> Text {
    let mut p = text("")
        .named("grounded-text")
        .text_size(15.0)
        .line_height(28.0)
        .text_color(move || c.get().fg);
    for (i, s) in sentences.iter().enumerate() {
        let state = (i < done).then_some(s.support);
        let checking = i == done && done < sentences.len();
        let fresh = done > 0 && i == done.saturating_sub(1);
        let select = select.clone();
        let lit = move || active.get().flatten() == Some(i);
        let piece = span(s.text.clone())
            .key(gui::key_of(&format!("sentence-{i}")))
            .underline(state == Some(GroundingSupport::Partial))
            .underline_offset(4.0)
            .radius(2.0)
            .background(move || {
                let t = c.get();
                if lit() {
                    Some(t.fill_active)
                } else if checking {
                    Some(t.accent.opacity(0.15))
                } else if state == Some(GroundingSupport::Unsupported) {
                    Some(t.status.red.bg)
                } else {
                    None
                }
            })
            .on_click(move |_| {
                active.set(Some(i));
                if let Some(select) = &select {
                    let _called = select.call(i);
                }
            });
        p = p.span(piece);
        match state {
            Some(GroundingSupport::Unsupported) => {
                // The no-source mark lights its sentence on hover, as a source chip does (a span itself takes no
                // hover in gui, filed).
                let it = Interaction::new();
                p = p.child(no_source(c, labels, fresh).interaction(it).on_hover(move |inside| {
                    if inside {
                        active.set(Some(i));
                    } else if active.get_untracked().flatten() == Some(i) {
                        active.set(None);
                    }
                }));
            }
            Some(st) => {
                for src in &s.sources {
                    let name = format!("{} {src}, {}", labels.source, labels.support(st).to_lowercase());
                    let it = Interaction::new();
                    p = p.child(
                        chip(c, src.clone(), name, fresh)
                            .interaction(it)
                            .on_hover(move |inside| {
                                if inside {
                                    active.set(Some(i));
                                } else if active.get_untracked().flatten() == Some(i) {
                                    active.set(None);
                                }
                            }),
                    );
                }
            }
            None => {}
        }
        if i.saturating_add(1) < sentences.len() {
            p = p.span(" ");
        }
    }
    p
}
