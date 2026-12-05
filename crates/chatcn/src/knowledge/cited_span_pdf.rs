//! An answer beside the PDF it cites: each citation is a pressed button that jumps the [`pdf_viewer`] to its exact
//! passage, and a passage pressed in the document lights the sentences that cite it.
//!
//! Built on [`pdf_viewer`]: the spans are its spans, the marked passage is its active span. Citations number by
//! first appearance in the answer. Every jump is instant: gui has no smooth programmatic scroll (filed by the
//! document viewer), which is what keyboard jumps and reduced motion want anyway.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Div, Element, Interaction, NamedKey, Ring, Role, Signal, Text, div, span, text, text_bound};

use shadcn::ShimmerExt;

use super::notebook_parts::{col, row};
use super::{PdfDocument, PdfSpan, PdfViewerProps, pdf_viewer};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A sentence of the answer and the spans it cites.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CitedSentence {
    /// The sentence, as the model wrote it.
    pub text: String,
    /// The ids of the spans it cites, in order.
    pub cite: Vec<String>,
}

impl CitedSentence {
    /// A sentence that cites nothing.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            cite: Vec::new(),
        }
    }
    setters!(cite: Vec<String>);
}

/// The words the element shows and says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CitedSpanPdfLabels {
    /// Above the question.
    pub question: String,
    /// While streaming, before the first sentence.
    pub waiting: String,
    /// Before a page number on a citation (`p.`).
    pub page: String,
    /// After a citation's number in its name (`show in the document`).
    pub show: String,
}

impl Default for CitedSpanPdfLabels {
    fn default() -> Self {
        Self {
            question: "Question".into(),
            waiting: "Reading the document".into(),
            page: "p.".into(),
            show: "show in the document".into(),
        }
    }
}

impl CitedSpanPdfLabels {
    setters!(question: String, waiting: String, page: String, show: String);
}

/// What the element shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CitedSpanPdfProps {
    /// Shown above the answer.
    pub question: String,
    /// Paragraphs of sentences.
    pub answer: Vec<Vec<CitedSentence>>,
    /// The cited document, as in [`pdf_viewer`].
    pub document: PdfDocument,
    /// The passages the answer cites.
    pub spans: Vec<PdfSpan>,
    /// The answer is still arriving.
    pub streaming: bool,
    /// The height in pixels (600).
    pub height: f32,
    /// Words.
    pub labels: CitedSpanPdfLabels,
}

impl CitedSpanPdfProps {
    /// An answer about `document`.
    #[must_use]
    pub fn new(document: PdfDocument) -> Self {
        Self {
            question: String::new(),
            answer: Vec::new(),
            document,
            spans: Vec::new(),
            streaming: false,
            height: 600.0,
            labels: CitedSpanPdfLabels::default(),
        }
    }
    setters!(
        question: String, answer: Vec<Vec<CitedSentence>>, document: PdfDocument, spans: Vec<PdfSpan>, streaming: bool,
        height: f32, labels: CitedSpanPdfLabels,
    );
}

/// A citation as drawn: its span, its number by first appearance, its page when the span is known.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Chip {
    id: String,
    n: usize,
    page: Option<u32>,
}

/// A sentence as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Sentence {
    text: String,
    chips: Vec<Chip>,
}

/// A paragraph as drawn; `caret` on the last one while streaming.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Paragraph {
    sentences: Vec<Sentence>,
    caret: bool,
    labels: CitedSpanPdfLabels,
}

/// The answer's paragraphs with every citation numbered by its first appearance.
fn paragraphs(p: &CitedSpanPdfProps) -> Vec<Paragraph> {
    let mut order: Vec<String> = Vec::new();
    let last = p.answer.len().saturating_sub(1);
    p.answer
        .iter()
        .enumerate()
        .map(|(i, para)| Paragraph {
            sentences: para
                .iter()
                .map(|s| Sentence {
                    text: s.text.clone(),
                    chips: s
                        .cite
                        .iter()
                        .map(|id| {
                            let n = match order.iter().position(|o| o == id) {
                                Some(at) => at.saturating_add(1),
                                None => {
                                    order.push(id.clone());
                                    order.len()
                                }
                            };
                            let page = p.spans.iter().find(|sp| sp.id == *id).map(|sp| sp.page);
                            Chip {
                                id: id.clone(),
                                n,
                                page,
                            }
                        })
                        .collect(),
                })
                .collect(),
            caret: p.streaming && i == last,
            labels: p.labels.clone(),
        })
        .collect()
}

/// A cited-span answer being built.
#[must_use]
pub struct CitedSpanPdf {
    props: Value<CitedSpanPdfProps>,
    active: Bind<Option<String>>,
}

/// Show an answer beside the PDF it cites.
pub fn cited_span_pdf<M>(props: impl IntoValue<CitedSpanPdfProps, M>) -> CitedSpanPdf {
    CitedSpanPdf {
        props: props.into_value(),
        active: Bind::default_value(None),
    }
}

impl CitedSpanPdf {
    /// Bind the marked passage.
    pub fn active_span(mut self, model: impl Into<gui::Model<Option<String>>>) -> Self {
        self.active = self.active.with_model(model);
        self
    }
    /// The passage marked at first.
    pub fn default_active_span(mut self, id: Option<String>) -> Self {
        self.active = self.active.with_default(id);
        self
    }
    /// Hear the marked passage change.
    pub fn on_active_span_change(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.active = self.active.on_change(f);
        self
    }
}

/// What the answer's parts share.
#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    active: once::UseModel<Option<String>>,
    page: Signal<u32>,
}

impl Cx {
    fn marked(self) -> Option<String> {
        self.active.get().flatten()
    }
    /// Mark the span and bring its page into view; pressing it again jumps back to it.
    fn jump(self, chip: &Chip) {
        self.active.set(Some(chip.id.clone()));
        if let Some(n) = chip.page {
            self.page.set(n);
        }
    }
}

impl IntoElement for CitedSpanPdf {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let c = use_chatcn();
            let active = once::use_model(self.active);
            // The viewer starts on the page of the span marked at mount.
            let first_page = gui::untrack(|| {
                let id = active.get().flatten()?;
                data.with(|p| p.spans.iter().find(|s| s.id == id).map(|s| s.page))
            });
            let page = Signal::new(first_page.unwrap_or(1));
            let cx = Cx { c, active, page };
            let paras = Computed::new(move || data.with(paragraphs));
            let waiting = move || data.with(|p| p.streaming && p.answer.iter().all(Vec::is_empty));

            let answer = col(16.0)
                .named("cited-span-pdf-answer")
                .width(pct(40.0))
                .flex_shrink(0.0)
                .padding(20.0)
                .overflow_y(Overflow::Scroll)
                .border_right(1.0)
                .border_color(move || c.get().border)
                .child(
                    col(4.0)
                        .child(
                            text_bound(move || data.with(|p| p.labels.question.clone()))
                                .text_size(12.0)
                                .font_weight(500)
                                .text_color(move || c.get().fg_muted),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.question.clone()))
                                .named("cited-span-pdf-question")
                                .role(Role::Heading)
                                .text_size(14.0)
                                .font_weight(600)
                                .line_height(20.0)
                                .text_color(move || c.get().fg),
                        ),
                )
                .child(show(waiting, move || {
                    text_bound(move || data.with(|p| p.labels.waiting.clone()))
                        .named("cited-span-pdf-waiting")
                        .role(Role::Status)
                        .text_size(14.0)
                        .font_weight(500)
                        .text_color(move || c.get().fg_subtle)
                        .shimmer(crate::motion::shimmer())
                }))
                .child(each(
                    move || paras.get().into_iter().enumerate().collect::<Vec<_>>(),
                    |(i, _)| *i,
                    move |para: gui::component::Row<(usize, Paragraph), usize>| {
                        dynamic_view(
                            move || para.with_item(|(_, p)| p.clone()),
                            move |p: &Paragraph| paragraph(cx, p).into_element(),
                        )
                    },
                ));

            let viewer = div().flex_grow(1.0).min_width(0.0).child(
                pdf_viewer(move || {
                    data.with(|p| {
                        PdfViewerProps::new(p.document.clone())
                            .spans(p.spans.clone())
                            .active_span(active.get().flatten())
                    })
                })
                .page(page)
                .on_span_click(move |id| active.set(Some(id))),
            );

            row(0.0)
                .named("cited-span-pdf")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| p.question.clone())))
                .align_items(Align::Stretch)
                .height(move || data.with(|p| p.height))
                .background(move || c.get().card)
                .border(1.0)
                .border_color(move || c.get().border)
                .radius(move || c.get().radius.xl)
                .overflow(Overflow::Hidden)
                .child(answer)
                .child(viewer)
        })
        .into_element()
    }
}

/// One paragraph: sentences as spans, each followed by its citations as inline buttons.
fn paragraph(cx: Cx, p: &Paragraph) -> Text {
    let c = cx.c;
    let mut t = text("")
        .named("cited-span-pdf-paragraph")
        .role(Role::Paragraph)
        .text_size(15.0)
        .line_height(24.0)
        .text_color(move || c.get().fg);
    let count = p.sentences.len();
    for (i, s) in p.sentences.iter().enumerate() {
        let ids: Vec<String> = s.chips.iter().map(|ch| ch.id.clone()).collect();
        let lit = move || cx.marked().is_some_and(|m| ids.contains(&m));
        let lit2 = lit.clone();
        t = t.span(
            span(s.text.clone())
                .key(gui::key_of(&format!("sentence-{i}")))
                .underline(lit)
                .underline_offset(3.0)
                .radius(2.0)
                .background(move || lit2().then(|| c.get().fill_active)),
        );
        for chip in &s.chips {
            t = t.span(" ").child(citation(cx, chip.clone(), &p.labels));
        }
        if i.saturating_add(1) < count {
            t = t.span(" ");
        }
    }
    if p.caret {
        t = t.span(span(" \u{258d}").text_color(move || c.get().fg_muted));
    }
    t
}

/// A citation: a pressed button named `1 p. 2, show in the document`.
fn citation(cx: Cx, chip: Chip, labels: &CitedSpanPdfLabels) -> Div {
    let c = cx.c;
    let i = Interaction::new();
    let page = chip.page.map(|n| format!("{} {n}", labels.page));
    let name = match &page {
        Some(page) => format!("{} {page}, {}", chip.n, labels.show),
        None => format!("{}, {}", chip.n, labels.show),
    };
    let id = chip.id.clone();
    let on = move || cx.marked().as_deref() == Some(id.as_str());
    let (on1, on2, on3) = (on.clone(), on.clone(), on.clone());
    let (press, key) = (chip.clone(), chip.clone());
    row(4.0)
        .named("cited-span-pdf-cite")
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .aria_label(Some(name))
        .aria_pressed(move || Some(if on() { gui::Toggled::True } else { gui::Toggled::False }))
        .margin_x(2.0)
        .padding_x(5.0)
        .height(18.0)
        .radius(move || c.get().radius.sm)
        .background(move || {
            let t = c.get();
            Some(if on1() {
                t.fg
            } else if i.hovered() {
                t.fill_hover
            } else {
                t.fill
            })
        })
        .cursor(Cursor::Pointer)
        .hit_slop(8.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| cx.jump(&press))
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                cx.jump(&key);
                true
            } else {
                false
            }
        })
        .child(
            text(chip.n.to_string())
                .aria_hidden(true)
                .text_size(11.0)
                .font_weight(600)
                .tabular_nums(true)
                .text_color(move || if on2() { c.get().card } else { c.get().fg }),
        )
        .child(page.map(|page| {
            text(page)
                .aria_hidden(true)
                .text_size(11.0)
                .text_color(move || if on3() { c.get().card } else { c.get().fg_muted })
        }))
}
