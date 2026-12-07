//! AI generated and AI assisted labels with a details popover, and a who-wrote-what view that marks the model's
//! sentences in the text.
//!
//! The mark is a small circle filled by how much the model wrote: full for generated, half for assisted. It reads at
//! 8 px, needs no colour, and avoids the sparkle, wand and robot cliches. Without details the label is text (readers
//! hear the full label even when it says only AI); with details it is a button that opens a popover with a provenance
//! bar (an image whose name gives both shares), the model, the date and the edits. [`ai_attribution`] marks the model's
//! runs on a soft fill with an underline while its switch is on, and a bar counts the split by characters.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Element, HasPopup, Role, div, span, text, text_bound};

use super::parts::{col, row, sr_text};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// How much the model wrote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AiKind {
    /// The model wrote it.
    #[default]
    Generated,
    /// A person wrote it with the model.
    Assisted,
}

impl AiKind {
    /// Its words (`AI generated`).
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Generated => "AI generated",
            Self::Assisted => "AI assisted",
        }
    }
}

/// The label's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AiSize {
    /// `AI`, for image corners and dense lists.
    Sm,
    /// The kind's words.
    #[default]
    Md,
    /// The words and the model's name.
    Lg,
}

/// Where the content came from.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct AiDetails {
    /// The model.
    pub model: Option<String>,
    /// When.
    pub date: Option<String>,
    /// Who edited it.
    pub edited_by: Option<String>,
    /// How many edits.
    pub edits: Option<u32>,
    /// How much the model wrote, 0 to 1.
    pub model_share: Option<f32>,
    /// A note.
    pub note: Option<String>,
}

impl AiDetails {
    /// Details naming `model`.
    #[must_use]
    pub fn new(model: Option<String>) -> Self {
        Self {
            model,
            ..Self::default()
        }
    }

    setters!(
        model: Option<String>,
        date: Option<String>,
        edited_by: Option<String>,
        edits: Option<u32>,
        model_share: Option<f32>,
        note: Option<String>
    );
}

/// Two shares that add up to 100, from one rounding: the model's share of `share` (0 to 1) and the people's rest.
/// A share that is not a number is unknown.
#[must_use]
pub fn split_percent(share: f32) -> Option<(u8, u8)> {
    if !share.is_finite() {
        return None;
    }
    let model = (share.clamp(0.0, 1.0) * 100.0).round();
    let model = (0_u8..=100).find(|n| f32::from(*n) >= model).unwrap_or(100);
    Some((model, 100_u8.saturating_sub(model)))
}

/// What an AI label shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct AiLabelProps {
    /// Generated or assisted.
    pub kind: AiKind,
    /// Its size.
    pub size: AiSize,
    /// Adds the popover.
    pub details: Option<AiDetails>,
    /// The words in place of the kind's, for translation.
    pub label: Option<String>,
}

impl AiLabelProps {
    /// A label of `kind`.
    #[must_use]
    pub fn new(kind: AiKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }

    setters!(kind: AiKind, size: AiSize, details: Option<AiDetails>, label: Option<String>);

    /// The full label, as a reader hears it.
    fn full(&self) -> String {
        let words = self.label.clone().unwrap_or_else(|| self.kind.words().to_owned());
        match self.details.as_ref().and_then(|d| d.model.clone()) {
            Some(m) => format!("{words}, {m}"),
            None => words,
        }
    }

    /// The words shown at its size.
    fn shown(&self) -> String {
        match self.size {
            AiSize::Sm => "AI".to_owned(),
            _ => self.label.clone().unwrap_or_else(|| self.kind.words().to_owned()),
        }
    }
}

/// The mark: a circle filled whole (generated) or by half (assisted).
fn mark(c: ChatcnHandle, kind: impl Fn() -> AiKind + Copy + 'static, size: f32) -> gui::Div {
    div()
        .named("ai-label-mark")
        .aria_hidden(true)
        .position(Position::Relative)
        .flex_shrink(0.0)
        .size(size)
        .radius(size / 2.0)
        .border(1.2)
        .border_color(move || c.get().fg_muted)
        .overflow(Overflow::Hidden)
        .child(
            div()
                .position(Position::Absolute)
                .left(Length::Px(0.0))
                .top(Length::Px(0.0))
                .bottom(Length::Px(0.0))
                .width(move || pct(if kind() == AiKind::Generated { 100.0 } else { 50.0 }))
                .background(move || Some(c.get().fg_muted)),
        )
}

/// An AI label.
pub fn ai_label<M>(props: impl IntoValue<AiLabelProps, M>) -> Element {
    let props: Value<AiLabelProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || read(&props));
        let kind = move || data.with(|p| p.kind);
        let size = Computed::new(move || data.with(|p| p.size));
        let face = move || {
            row(5.0)
                .named("ai-label")
                .inline(true)
                .flex_shrink(0.0)
                .height(move || match size.get() {
                    AiSize::Sm => 18.0,
                    AiSize::Md => 22.0,
                    AiSize::Lg => 28.0,
                })
                .padding_x(move || if size.get() == AiSize::Lg { 9.0 } else { 6.0 })
                .radius(move || c.get().radius.sm)
                .background(move || Some(c.get().fill))
                .text_size(move || match size.get() {
                    AiSize::Sm => 10.0,
                    AiSize::Md => 11.0,
                    AiSize::Lg => 12.0,
                })
                .font_weight(600)
                .text_color(move || c.get().fg_muted)
                .child(dynamic_view(
                    move || size.get(),
                    move |s| {
                        mark(
                            c,
                            kind,
                            match s {
                                AiSize::Sm => 8.0,
                                AiSize::Md => 9.0,
                                AiSize::Lg => 11.0,
                            },
                        )
                    },
                ))
                .child(
                    text_bound(move || data.with(AiLabelProps::shown))
                        .aria_hidden(true)
                        .nowrap(true),
                )
                .child(show(
                    move || {
                        size.get() == AiSize::Lg && data.with(|p| p.details.as_ref().is_some_and(|d| d.model.is_some()))
                    },
                    move || {
                        text_bound(move || {
                            data.with(|p| p.details.as_ref().and_then(|d| d.model.clone()))
                                .unwrap_or_default()
                        })
                        .aria_hidden(true)
                        .nowrap(true)
                        .font_weight(400)
                        .text_color(move || c.get().fg_subtle)
                    },
                ))
        };
        dynamic_view(
            move || data.with(|p| p.details.is_some()),
            move |&has| {
                if !has {
                    return face()
                        .child(sr_text(move || data.with(AiLabelProps::full)))
                        .into_element();
                }
                let i = Interaction::new();
                let trigger = face()
                    .named("ai-label-trigger")
                    .role(Role::Button)
                    .focusable()
                    .interaction(i)
                    .aria_label(move || Some(data.with(AiLabelProps::full)))
                    .aria_has_popup(HasPopup::Dialog)
                    .cursor(Cursor::Pointer)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .transition(Properties::COLORS)
                    .duration_ms(motion::FAST * 1000.0);
                crate::primitives::popover::popover(trigger, move |p| {
                    p.padding(14.0).child(details(c, data).width(260.0))
                })
                .into_element()
            },
        )
    })
    .into_element()
}

/// The popover: the provenance bar, then the model, the date and the edits.
fn details(c: ChatcnHandle, data: Computed<AiLabelProps>) -> gui::Div {
    let d = move || data.with(|p| p.details.clone()).unwrap_or_default();
    let split = move || d().model_share.and_then(split_percent);
    let fact = move |name: &'static str, value: Box<dyn Fn() -> Option<String>>| {
        let value = std::rc::Rc::new(value);
        let v2 = value.clone();
        show(
            move || value().is_some(),
            move || {
                let v = v2.clone();
                row(8.0)
                    .justify_content(Justify::Between)
                    .text_size(12.0)
                    .child(text(name).text_color(move || c.get().fg_muted))
                    .child(text_bound(move || v().unwrap_or_default()).text_align(TextAlign::Right))
            },
        )
    };
    col(10.0)
        .named("ai-label-details")
        .child(
            text_bound(move || data.with(AiLabelProps::full))
                .font_weight(600)
                .text_size(13.0),
        )
        .child(show(
            move || split().is_some(),
            move || share_bar(c, move || split().unwrap_or((0, 100)), "ai-label-provenance"),
        ))
        .child(fact("Model", Box::new(move || d().model)))
        .child(fact("Date", Box::new(move || d().date)))
        .child(fact("Edited by", Box::new(move || d().edited_by)))
        .child(fact("Edits", Box::new(move || d().edits.map(|n| n.to_string()))))
        .child(show(
            move || d().note.is_some(),
            move || {
                text_bound(move || d().note.unwrap_or_default())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
}

/// The split as a bar between its two shares in words: the model's in ink, the people's in gray. An image for
/// readers, named with both shares.
fn share_bar(c: ChatcnHandle, split: impl Fn() -> (u8, u8) + Copy + 'static, name: &'static str) -> gui::Div {
    row(8.0)
        .named(name)
        .role(Role::Image)
        .aria_label(move || {
            let (m, p) = split();
            Some(format!("The model wrote {m}%, people {p}%"))
        })
        .text_size(11.0)
        .text_color(move || c.get().fg_muted)
        .child(
            text_bound(move || format!("Model {}%", split().0))
                .aria_hidden(true)
                .nowrap(true),
        )
        .child(
            div()
                .aria_hidden(true)
                .flex_grow(1.0)
                .min_width(60.0)
                .max_width(120.0)
                .height(5.0)
                .radius(3.0)
                .overflow(Overflow::Hidden)
                .background(move || Some(c.get().fill_active))
                .child(
                    div()
                        .height(5.0)
                        .width(move || pct(f32::from(split().0)))
                        .background(move || Some(c.get().fg)),
                ),
        )
        .child(
            text_bound(move || format!("People {}%", split().1))
                .aria_hidden(true)
                .nowrap(true),
        )
}

/// Who wrote a run of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AiAuthor {
    /// A person.
    #[default]
    Person,
    /// The model.
    Model,
}

/// A run of text and who wrote it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct AiSegment {
    /// The words, kept verbatim.
    pub text: String,
    /// Who wrote them.
    pub by: AiAuthor,
}

impl AiSegment {
    /// `text` written by `by`.
    #[must_use]
    pub fn new(text: impl Into<String>, by: AiAuthor) -> Self {
        Self { text: text.into(), by }
    }
}

/// The model's share of `paragraphs` by characters, none when there is no text.
#[must_use]
pub fn model_share(paragraphs: &[Vec<AiSegment>]) -> Option<f32> {
    let (mut model, mut all) = (0_usize, 0_usize);
    for s in paragraphs.iter().flatten() {
        let n = s.text.chars().count();
        all = all.saturating_add(n);
        if s.by == AiAuthor::Model {
            model = model.saturating_add(n);
        }
    }
    (all > 0).then(|| {
        let ratio = crate::observability::parts::fd(model) / crate::observability::parts::fd(all);
        crate::observability::parts::narrow(ratio)
    })
}

/// What an attribution view shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AiAttributionProps {
    /// Paragraphs of runs, in reading order.
    pub paragraphs: Vec<Vec<AiSegment>>,
    /// Hides the switch and the bar.
    pub bare: bool,
    /// The switch's name.
    pub label: String,
}

impl Default for AiAttributionProps {
    fn default() -> Self {
        Self {
            paragraphs: Vec::new(),
            bare: false,
            label: "Show who wrote what".to_owned(),
        }
    }
}

impl AiAttributionProps {
    /// A view over `paragraphs`.
    #[must_use]
    pub fn new(paragraphs: Vec<Vec<AiSegment>>) -> Self {
        Self {
            paragraphs,
            ..Self::default()
        }
    }

    setters!(paragraphs: Vec<Vec<AiSegment>>, bare: bool, label: String);
}

/// An attribution view being built: the marking is on by the caller's `show` or its own switch (`default_show`).
#[must_use]
pub struct AiAttribution {
    props: Value<AiAttributionProps>,
    show: Bind<bool>,
}

/// Who wrote what, in the text itself.
pub fn ai_attribution<M>(props: impl IntoValue<AiAttributionProps, M>) -> AiAttribution {
    AiAttribution {
        props: props.into_value(),
        show: Bind::default(),
    }
}

impl AiAttribution {
    bind_setters!(show: bool, show, show_value, default_show, on_show_change);
}

impl IntoElement for AiAttribution {
    fn into_element(self) -> Element {
        let Self { props, show: on } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || read(&props));
            let on = once::use_model(on);
            let marked = move || on.get().unwrap_or(false);
            let split = Computed::new(move || data.with(|p| model_share(&p.paragraphs)).and_then(split_percent));
            col(12.0)
                .named("ai-attribution")
                .text_color(move || c.get().fg)
                .child(show(
                    move || !data.with(|p| p.bare),
                    move || {
                        col(8.0)
                            .child(
                                row(8.0)
                                    .text_size(13.0)
                                    .child(
                                        shadcn::switch()
                                            .small(true)
                                            .checked(marked)
                                            .on_change(gui::Callback::new(move |v: bool| on.set(v)))
                                            .class(move |d| {
                                                d.named("ai-attribution-switch")
                                                    .aria_label(move || Some(data.with(|p| p.label.clone())))
                                            }),
                                    )
                                    .child(text_bound(move || data.with(|p| p.label.clone()))),
                            )
                            .child(show(
                                move || marked() && split.get().is_some(),
                                move || share_bar(c, move || split.get().unwrap_or((0, 100)), "ai-attribution-bar"),
                            ))
                    },
                ))
                .child(each(
                    move || {
                        data.with(|p| {
                            p.paragraphs
                                .iter()
                                .enumerate()
                                .map(|(i, para)| (i, para.clone()))
                                .collect::<Vec<_>>()
                        })
                    },
                    |(i, para): &(usize, Vec<AiSegment>)| {
                        let mut k = i.to_string();
                        // The whole paragraph is its key (each run's author and words), so a row's item never
                        // changes under it: a changed paragraph is a new row.
                        for s in para {
                            k.push(if s.by == AiAuthor::Model { '\u{1e}' } else { '\u{1f}' });
                            k.push_str(&s.text);
                        }
                        k
                    },
                    move |item| {
                        let para = item.with_item(|(_, p)| p.clone());
                        let t = para.iter().fold(text(""), |t, s| {
                            let model = s.by == AiAuthor::Model;
                            t.span(
                                span(s.text.clone())
                                    .background(move || (model && marked()).then(|| c.get().fill_active))
                                    .underline(move || model && marked())
                                    .text_color(move || {
                                        if model && marked() {
                                            c.get().fg
                                        } else {
                                            c.get().fg_muted
                                        }
                                    }),
                            )
                        });
                        t.named("ai-attribution-paragraph")
                            .text_size(14.0)
                            .line_height(gui::LineHeight::Relative(1.9))
                    },
                ))
        })
        .into_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_shares_come_from_one_rounding() {
        assert_eq!(split_percent(0.625), Some((63, 37)));
        assert_eq!(split_percent(1.0), Some((100, 0)));
        assert_eq!(split_percent(f32::NAN), None);
        assert_eq!(split_percent(-1.0), Some((0, 100)));
    }

    #[test]
    fn the_share_counts_characters_not_bytes() {
        let p = vec![vec![
            AiSegment::new("ab", AiAuthor::Person),
            AiSegment::new("éé", AiAuthor::Model),
        ]];
        assert_eq!(model_share(&p), Some(0.5));
        assert_eq!(model_share(&[]), None);
    }
}
