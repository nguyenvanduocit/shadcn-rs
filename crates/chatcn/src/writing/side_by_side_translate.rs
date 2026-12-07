//! Source and translation set side by side as prose, paragraph against paragraph, with the pair in focus lit: a
//! sentence and its counterpart take the accent tint while the rest steps back to gray.
//!
//! Each paragraph is a list of sentence pairs; the two sides read as prose and line up row by row, so a long
//! translation never drifts. A sentence without a target yet holds its place while streaming. Tab moves through the
//! source sentences, each a focus stop named by its sentence and described by its translation; focusing or clicking
//! one lights its pair. `active_id` lets another view drive the pairing. Each side sets its direction, so a right to
//! left target works next to a left to right source.
//!
//! gui text spans have no hover or focus of their own, so a sentence is lit by focus, click or `active_id`, not by
//! hover, and its focus stop is a slim inline anchor before it (filed).

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Role, div, span, text, text_bound, text_spans};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{Latest, col, glyph, plural, row};
use crate::evals::scores_parts::OnePress;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One of the two languages.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TranslateLanguage {
    /// Its name (`German`).
    pub label: String,
    /// Its BCP 47 code (`de`).
    pub lang: String,
    /// Its reading direction.
    pub dir: Direction,
}

impl TranslateLanguage {
    /// A left to right language.
    #[must_use]
    pub fn new(label: impl Into<String>, lang: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            lang: lang.into(),
            dir: Direction::Ltr,
        }
    }

    setters!(dir: Direction);
}

/// A sentence and its translation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TranslatePair {
    /// Unique id.
    pub id: String,
    /// The source sentence.
    pub source: String,
    /// Its translation, once it arrived.
    pub target: Option<String>,
}

impl TranslatePair {
    /// A pair `id` whose source is `source`, not translated yet.
    #[must_use]
    pub fn new(id: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            target: None,
        }
    }

    /// Its translation.
    #[must_use]
    pub fn target(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }
}

/// Where a translation is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TranslateStatus {
    /// Done, or not started.
    #[default]
    Idle,
    /// Sentences are arriving.
    Streaming,
    /// It stopped with an error; translated sentences stay.
    Error,
}

/// What a side by side translation shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct SideBySideTranslateProps {
    /// The source language.
    pub from: TranslateLanguage,
    /// The target language.
    pub to: TranslateLanguage,
    /// Sentence pairs by paragraph.
    pub paragraphs: Vec<Vec<TranslatePair>>,
    /// Where it is.
    pub status: TranslateStatus,
    /// What went wrong and how to fix it.
    pub error: Option<String>,
    /// Retry (and Translate again). Without it neither shows.
    pub on_retry: Option<Callback<()>>,
}

impl SideBySideTranslateProps {
    /// `paragraphs` translated from `from` to `to`.
    #[must_use]
    pub fn new(from: TranslateLanguage, to: TranslateLanguage, paragraphs: Vec<Vec<TranslatePair>>) -> Self {
        Self {
            from,
            to,
            paragraphs,
            ..Self::default()
        }
    }

    setters!(
        from: TranslateLanguage,
        to: TranslateLanguage,
        paragraphs: Vec<Vec<TranslatePair>>,
        status: TranslateStatus,
        error: Option<String>,
    );

    /// Retry: `f()`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// How many sentences are translated.
    #[must_use]
    pub fn translated(&self) -> usize {
        self.paragraphs.iter().flatten().filter(|p| p.target.is_some()).count()
    }
}

/// A side by side translation being built; see [`side_by_side_translate`].
#[must_use]
pub struct SideBySideTranslate {
    props: Value<SideBySideTranslateProps>,
    active: Bind<Option<String>>,
}

/// Source and translation side by side (`props` a value or a closure).
pub fn side_by_side_translate<M>(props: impl IntoValue<SideBySideTranslateProps, M>) -> SideBySideTranslate {
    SideBySideTranslate {
        props: props.into_value(),
        active: Bind::default_value(None),
    }
}

impl SideBySideTranslate {
    bind_setters!(active: Option<String>, active_model, active_id, default_active_id, on_active_id_change);
}

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    lit: Computed<Option<String>>,
    set: gui::Signal<Option<Callback<Option<String>>>>,
}

impl Cx {
    fn light(self, id: &str) {
        if let Some(f) = self.set.get_untracked() {
            f.call(Some(id.to_owned()));
        }
    }
}

/// A side's paragraph: its sentences as prose in one bound paragraph, each lit with its pair, so a translation that
/// streams in rebinds the words and mounts nothing.
fn side(cx: Cx, pairs: impl Fn() -> Vec<TranslatePair> + Copy + 'static, source: bool, dir: Direction) -> gui::Div {
    let c = cx.c;
    let para = text_spans(move || {
        let lit = cx.lit.get();
        let t = c.get();
        let mut out = Vec::new();
        for (n, p) in pairs().into_iter().enumerate() {
            if n > 0 {
                out.push(span(" "));
            }
            let on = lit.as_deref() == Some(p.id.as_str());
            let words = if source {
                Some(p.source.clone())
            } else {
                p.target.clone()
            };
            out.push(match words {
                Some(w) => {
                    let id = p.id;
                    span(w)
                        .text_color(if lit.is_some() && !on { t.fg_subtle } else { t.fg })
                        .background(on.then(|| t.accent.opacity(0.18)))
                        .radius(3.0)
                        .on_click(move |_| cx.light(&id))
                }
                // A sentence still on its way holds its place.
                None => span("\u{a0}".repeat(p.source.chars().count().clamp(8, 80) / 2)).background(Some(t.fill)),
            });
        }
        out
    })
    .named(if source {
        "side-by-side-translate-source"
    } else {
        "side-by-side-translate-target"
    })
    .direction(dir)
    .text_size(14.0)
    .line_height(LineHeight::Px(25.0))
    .min_width(0.0);
    let mut side = div().position(Position::Relative).min_width(0.0).child(para);
    if source {
        // One focus stop per sentence, keyed by its id outside the text, so focus survives the text rebinding.
        side = side.child(
            div()
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .width(1.0)
                .child(each(
                    pairs,
                    |p: &TranslatePair| p.id.clone(),
                    move |r| {
                        let i = Interaction::new();
                        let id = r.key();
                        let _seen = gui::watch(
                            move || i.focused(),
                            move |f, _| {
                                if *f {
                                    cx.light(&id);
                                }
                            },
                        );
                        div()
                            .named("side-by-side-translate-sentence")
                            .role(Role::Mark)
                            .interaction(i)
                            .focusable()
                            .width(1.0)
                            .height(1.0)
                            .aria_label(move || Some(r.with_item(|p| p.source.clone())))
                            .aria_description(move || r.with_item(|p| p.target.clone()).unwrap_or_default())
                    },
                )),
        );
    }
    side
}

impl IntoElement for SideBySideTranslate {
    fn into_element(self) -> Element {
        let Self { props, active } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let active = once::use_model(active);
            // The lit pair, only while its id is still in the data.
            let lit = Computed::new(move || {
                let id = active.get().flatten()?;
                data.with(|p| p.paragraphs.iter().flatten().any(|x| x.id == id))
                    .then_some(id)
            });
            let set = gui::Signal::new(Some(Callback::new(move |v: Option<String>| active.set(v))));
            let cx = Cx { c, lit, set };
            // Retry and Translate again are answered by the app: held only while its callback runs.
            let press = OnePress::new(|| ());
            let retry = move || {
                press.run(|| {
                    if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                        f.call(());
                    }
                });
            };
            let header = div()
                .display(Display::Grid)
                .grid_columns(vec![gui::style::Track::Fr(1.0); 2])
                .column_gap(36.0)
                .padding_bottom(12.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    text_bound(move || data.with(|p| p.from.label.clone()))
                        .text_size(12.0)
                        .font_weight(600),
                )
                .child(
                    row(8.0)
                        .child(
                            text_bound(move || data.with(|p| p.to.label.clone()))
                                .text_size(12.0)
                                .font_weight(600),
                        )
                        .child(
                            text_bound(move || data.with(|p| plural(p.translated(), "sentence", "sentences")))
                                .named("side-by-side-translate-count")
                                .text_size(11.0)
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(show(
                            move || data.with(|p| p.status == TranslateStatus::Streaming),
                            move || {
                                shadcn::spinner()
                                    .size(12.0)
                                    .named("side-by-side-translate-streaming")
                                    .aria_label(Some("Translating".to_owned()))
                            },
                        )),
                );
            let error = move || {
                row(10.0)
                    .named("side-by-side-translate-error")
                    .role(Role::Alert)
                    .align_items(Align::Start)
                    .padding(12.0)
                    .radius(move || c.get().radius.lg)
                    .border(1.0)
                    .border_color(move || c.get().status.red.border)
                    .background(move || c.get().status.red.bg)
                    .child(
                        glyph(gui::Icon::CircleAlert, 14.0)
                            .margin_top(3.0)
                            .text_color(move || c.get().status.red.fg),
                    )
                    .child(
                        text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                            .flex_grow(1.0)
                            .flex_shrink(1.0)
                            .min_width(0.0)
                            .text_size(13.0),
                    )
                    .child(show(
                        move || data.with(|p| p.on_retry.is_some()),
                        move || {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .child(text("Retry"))
                                .into_div()
                                .named("side-by-side-translate-retry")
                                .on_click(move |_| retry())
                        },
                    ))
            };
            let body = col(24.0).named("side-by-side-translate-body").child(each(
                move || data.with(|p| p.paragraphs.clone()),
                |para: &Vec<TranslatePair>| para.first().map(|p| p.id.clone()).unwrap_or_default(),
                move |row| {
                    div()
                        .named("side-by-side-translate-paragraph")
                        .display(Display::Grid)
                        .grid_columns(vec![gui::style::Track::Fr(1.0); 2])
                        .column_gap(36.0)
                        .align_items(Align::Start)
                        // Keyed only on the writing direction, which changes with the language, never with a
                        // streamed sentence.
                        .child(dynamic_view(
                            move || data.with(|p| p.from.dir),
                            move |dir: &Direction| {
                                side(cx, move || row.with_item(Clone::clone), true, *dir).into_element()
                            },
                        ))
                        .child(dynamic_view(
                            move || data.with(|p| p.to.dir),
                            move |dir: &Direction| {
                                side(cx, move || row.with_item(Clone::clone), false, *dir).into_element()
                            },
                        ))
                },
            ));
            col(16.0)
                .named("side-by-side-translate")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| format!("{} to {}", p.from.label, p.to.label))))
                .text_color(move || c.get().fg)
                .child(header)
                .child(show(
                    move || data.with(|p| p.status == TranslateStatus::Error && p.error.is_some()),
                    error,
                ))
                .child(show(
                    move || data.with(|p| p.paragraphs.iter().all(Vec::is_empty)),
                    move || {
                        text("Paste or drop a document to translate it sentence by sentence.")
                            .named("side-by-side-translate-empty")
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(body)
                .child(show(
                    move || {
                        data.with(|p| {
                            p.status == TranslateStatus::Idle
                                && p.on_retry.is_some()
                                && p.paragraphs.iter().any(|x| !x.is_empty())
                        })
                    },
                    move || {
                        row(0.0).justify_content(Justify::End).child(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .child(glyph(gui::Icon::RefreshCw, 13.0))
                                .child(text("Translate again"))
                                .into_div()
                                .named("side-by-side-translate-again")
                                .on_click(move |_| retry()),
                        )
                    },
                ))
        })
        .into_element()
    }
}
