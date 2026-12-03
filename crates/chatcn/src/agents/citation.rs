//! Citation: an inline numbered source, as a small pill on the baseline or a raised number, with a hover card:
//! the site, the title, the snippet with the passage that supports the claim highlighted (a fill and full ink, which
//! reads in any theme), and Open and Copy link.
//!
//! Each citation is a link named "Source 1: title". A pointer resting on it opens the card after 200 ms; focus
//! opens it at once; Escape closes it; Enter opens the source (through `on_open`). The hit area reaches 24 px
//! without moving the line. Put it in a paragraph as an inline child: `text("…").child(citation(..)).span(".")`.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::PointerKind;
use gui::events::TouchPhase;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Element, Icon, ImageSource, Model, NamedKey, Role, Span, div, icon, span, text_bound,
    text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, button, hover_card};

use crate::agents::parts::{Latest, initial, letter_tile};
use crate::content::domain_of;
use crate::hooks::copy::use_copy;
use crate::theme::{ChatcnTokens, use_chatcn};

/// How long a pointer rests on a citation before its card opens.
pub const CITATION_OPEN_DELAY: Duration = Duration::from_millis(200);

/// Where a citation points.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CitationSource {
    /// Its address.
    pub url: String,
    /// Its title.
    pub title: Option<String>,
    /// A passage from it.
    pub snippet: Option<String>,
    /// The exact words that support the claim; highlighted where they appear in the snippet.
    pub quote: Option<String>,
    /// Its favicon, in place of the letter tile.
    pub favicon: Option<ImageSource>,
}

impl CitationSource {
    setters!(
        url: String,
        title: Option<String>,
        snippet: Option<String>,
        quote: Option<String>,
        favicon: Option<ImageSource>,
    );

    /// A source at `url`.
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }
}

/// A pill on the baseline or a raised number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CitationVariant {
    /// A small pill on the baseline.
    #[default]
    Inline,
    /// A raised number, for dense text.
    Superscript,
}

/// What a citation shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CitationProps {
    /// Its number: the source's position in Sources.
    pub index: usize,
    /// Where it points.
    pub source: CitationSource,
    /// Pill or superscript.
    pub variant: CitationVariant,
    /// The source opened: its url (in a new tab on the web).
    pub on_open: Option<Callback<String>>,
}

impl CitationProps {
    setters!(index: usize, source: CitationSource, variant: CitationVariant);

    /// Citation `index` of `source`.
    #[must_use]
    pub fn new(index: usize, source: CitationSource) -> Self {
        Self {
            index,
            source,
            ..Self::default()
        }
    }

    /// Set [`on_open`](Self::on_open): `f(url)`.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }
}

/// A citation being built: its card's open state is the caller's (`open`) or its own (`default_open`).
#[must_use]
pub struct Citation {
    props: Value<CitationProps>,
    open: Bind<bool>,
}

/// A citation showing `props` (a value or a closure).
pub fn citation<M>(props: impl IntoValue<CitationProps, M>) -> Citation {
    Citation {
        props: props.into_value(),
        open: Bind::default(),
    }
}

impl Citation {
    /// Whether the card is open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The card starts open (or not), kept by the citation.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every change of the open state.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }
}

/// The snippet as spans, `quote` on a fill in full ink where it appears.
pub(crate) fn quoted(t: &ChatcnTokens, snippet: &str, quote: Option<&str>) -> Vec<Span> {
    let found = quote
        .filter(|q| !q.is_empty())
        .and_then(|q| snippet.find(q).map(|at| (at, q.len())));
    let Some((at, len)) = found else {
        return vec![span(snippet.to_owned()).text_color(t.fg_muted)];
    };
    let end = at.saturating_add(len);
    let (before, hit, after) = (
        snippet.get(..at).unwrap_or_default(),
        snippet.get(at..end).unwrap_or_default(),
        snippet.get(end..).unwrap_or_default(),
    );
    vec![
        span(before.to_owned()).text_color(t.fg_muted),
        span(hit.to_owned())
            .text_color(t.fg)
            .background(t.fill_active)
            .radius(t.radius.xs),
        span(after.to_owned()).text_color(t.fg_muted),
    ]
}

impl IntoElement for Citation {
    fn into_element(self) -> Element {
        let Self { props, open } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let sup = Computed::new(move || data.with(|p| p.variant) == CitationVariant::Superscript);
            let open = once::use_model(open);
            // The card shows the model; every open and close, the card's own and focus's, goes through
            // `open.set`, which writes the caller's model (or the kept value) and tells `on_open_change`.
            let shown = gui::Signal::new(open.get_untracked().unwrap_or(false));
            let _from_model = gui::watch(move || open.get(), move |v, _| shown.set(v.unwrap_or(false)));
            let i = Interaction::new();
            // Focus, in any modality, opens the card at once (the pointer waits for the delay).
            let _focus = gui::watch(
                move || i.focused(),
                move |f, _| {
                    if *f {
                        open.set(true);
                    }
                },
            );
            let go = move || {
                let url = data.with(|p| p.source.url.clone());
                if let Some(f) = latest.now(|p| p.on_open.clone()) {
                    let _ = f.call(url);
                }
            };
            let go_key = go;
            // A touch has no hover to preview with: its first tap opens the card, a tap while the card is open
            // opens the source. Whether the card was open is taken as the finger goes down, before the tap's
            // focus opens it; the tap's click comes before `Ended` (gui's `on_touch`).
            let touch: Rc<Cell<Option<bool>>> = Rc::default();
            let on_down = touch.clone();
            let on_click = move || match touch.take() {
                Some(false) => open.set(true),
                _ => go(),
            };
            let trigger = div()
                .named("citation")
                .role(Role::Link)
                .aria_label(move || {
                    data.with(|p| {
                        let title = p.source.title.clone().unwrap_or_else(|| domain_of(&p.source.url));
                        Some(format!("Source {}: {title}", p.index))
                    })
                })
                .focusable()
                .interaction(i)
                .hit_slop(4.0)
                .cursor(Cursor::Pointer)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .margin_x(2.0)
                .min_width(move || if sup.get() { 0.0 } else { 18.0 })
                .height(move || if sup.get() { 12.0 } else { 18.0 })
                .padding_x(move || if sup.get() { 1.0 } else { 5.0 })
                .top(move || if sup.get() { -6.0 } else { 0.0 })
                .radius(move || c.get().radius.xs)
                .background(move || {
                    if sup.get() {
                        None
                    } else if i.hovered() || i.focused() {
                        Some(c.get().fill_hover)
                    } else {
                        Some(c.get().fill)
                    }
                })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .font_family(move || c.mono())
                .text_size(move || if sup.get() { 10.0 } else { 11.0 })
                .tabular_nums(true)
                .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
                .on_touch(move |ev| match ev.phase {
                    TouchPhase::Started if ev.kind == PointerKind::Touch => {
                        on_down.set(Some(gui::untrack(|| shown.get())));
                    }
                    TouchPhase::Started | TouchPhase::Moved => {}
                    TouchPhase::Ended | TouchPhase::Cancelled => on_down.set(None),
                })
                .on_click(move |_| on_click())
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Enter) {
                        go_key();
                        true
                    } else {
                        false
                    }
                })
                .child(text_bound(move || data.with(|p| p.index.to_string())));
            let copier = use_copy();
            let card = hover_card(trigger, move |panel| {
                panel.width(320.0).padding(14.0).child(
                    div()
                        .named("citation-card")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .text_size(13.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .child(letter_tile(
                                    c,
                                    move || data.with(|p| initial(&domain_of(&p.source.url))),
                                    move || data.with(|p| p.source.favicon.clone()),
                                ))
                                .child(
                                    text_bound(move || data.with(|p| domain_of(&p.source.url)))
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_subtle),
                                ),
                        )
                        .child(show(
                            move || data.with(|p| p.source.title.is_some()),
                            move || {
                                text_bound(move || data.with(|p| p.source.title.clone().unwrap_or_default()))
                                    .named("citation-title")
                                    .font_weight(500)
                                    .text_color(move || c.get().fg)
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.source.snippet.is_some()),
                            move || {
                                text_spans(move || {
                                    let t = c.get();
                                    data.with(|p| {
                                        quoted(
                                            &t,
                                            p.source.snippet.as_deref().unwrap_or_default(),
                                            p.source.quote.as_deref(),
                                        )
                                    })
                                })
                                .named("citation-snippet")
                                .line_height(LineHeight::Px(20.0))
                            },
                        ))
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(4.0)
                                .child(
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .named("citation-open")
                                        .icon_start(icon(Icon::ExternalLink))
                                        .child("Open")
                                        .on_click(move |_| go()),
                                )
                                .child(
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .named("citation-copy")
                                        .icon_start(icon(Icon::Link2))
                                        .child(text_bound(move || {
                                            if copier.copied() { "Copied" } else { "Copy link" }.to_owned()
                                        }))
                                        .on_click(move |_| {
                                            copier.copy(gui::untrack(|| data.with(|p| p.source.url.clone())))
                                        }),
                                ),
                        ),
                )
            })
            .open(shown)
            .on_open_change(move |v: bool| open.set(v))
            .open_delay(CITATION_OPEN_DELAY);
            div().inline(true).position(Position::Relative).child(card)
        })
        .into_element()
    }
}
