//! Sources: the sources behind an answer, as a stack of letter tiles and a count ("5 sources") that opens into a
//! numbered list whose numbers match the citations. A tile is the domain's first letter on gray, so a row of
//! sources stays as calm as the text around it; a favicon shows instead when given.
//!
//! The list is ordered, its numbers real list positions; each source is a link named "Source 1: title" that a
//! press or Enter opens (through `on_open`). Tiles are decorative and hidden from readers. Hover changes the
//! background only.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, ImageSource, Model, NamedKey, Role, div, icon, text_bound};
use shadcn::{CollapsibleOptions, collapsible};

use crate::agents::parts::{Latest, initial, letter_tile};
use crate::content::domain_of;
use crate::contract::ChatcnPart;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A source: where a claim comes from.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Source {
    /// Its address.
    pub url: String,
    /// Its title.
    pub title: Option<String>,
    /// A passage from it.
    pub snippet: Option<String>,
    /// Its site; read from `url` when `None`.
    pub domain: Option<String>,
    /// Its favicon, in place of the letter tile.
    pub favicon: Option<ImageSource>,
    /// The id citations point at.
    pub id: Option<String>,
}

impl Source {
    setters!(
        url: String,
        title: Option<String>,
        snippet: Option<String>,
        domain: Option<String>,
        favicon: Option<ImageSource>,
        id: Option<String>,
    );

    /// A source at `url`.
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }

    /// The site shown: [`Self::domain`], else the host of `url`.
    #[must_use]
    pub fn shown_domain(&self) -> String {
        self.domain.clone().unwrap_or_else(|| domain_of(&self.url))
    }

    /// The title shown: [`Self::title`], else the site.
    #[must_use]
    pub fn shown_title(&self) -> String {
        self.title.clone().unwrap_or_else(|| self.shown_domain())
    }
}

/// The sources a message's parts carry, in order: web sources, and documents by their title.
#[must_use]
pub fn sources_from_parts(parts: &[ChatcnPart]) -> Vec<Source> {
    parts
        .iter()
        .filter_map(|p| match p {
            ChatcnPart::SourceUrl { source_id, url, title } => Some(Source {
                url: url.clone(),
                title: title.clone(),
                id: Some(source_id.clone()),
                ..Source::default()
            }),
            ChatcnPart::SourceDocument {
                source_id,
                title,
                filename,
                ..
            } => Some(Source {
                title: Some(title.clone()),
                domain: filename.clone(),
                id: Some(source_id.clone()),
                ..Source::default()
            }),
            _ => None,
        })
        .collect()
}

/// What a sources row shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SourcesProps {
    /// The sources, in citation order.
    pub sources: Vec<Source>,
    /// Replaces "5 sources".
    pub label: Option<String>,
    /// Tiles in the stack. Four by default.
    pub max_tiles: usize,
    /// A source pressed: its url (opened in a new tab on the web).
    pub on_open: Option<Callback<String>>,
}

impl Default for SourcesProps {
    fn default() -> Self {
        Self {
            sources: Vec::new(),
            label: None,
            max_tiles: 4,
            on_open: None,
        }
    }
}

impl SourcesProps {
    setters!(sources: Vec<Source>, label: Option<String>, max_tiles: usize);

    /// These sources.
    #[must_use]
    pub fn new(sources: Vec<Source>) -> Self {
        Self {
            sources,
            ..Self::default()
        }
    }

    /// Set [`on_open`](Self::on_open): `f(url)`.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }

    /// The count's words: [`Self::label`], else "5 sources".
    #[must_use]
    pub fn shown_label(&self) -> String {
        self.label.clone().unwrap_or_else(|| match self.sources.len() {
            1 => "1 source".to_owned(),
            n => format!("{n} sources"),
        })
    }
}

/// A sources row being built: collapsed by default; open is the caller's (`open`) or its own (`default_open`).
#[must_use]
pub struct Sources {
    props: Value<SourcesProps>,
    open: Bind<bool>,
}

/// A sources row showing `props` (a value, or a closure that reads the message).
pub fn sources<M>(props: impl IntoValue<SourcesProps, M>) -> Sources {
    Sources {
        props: props.into_value(),
        open: Bind::default(),
    }
}

impl Sources {
    /// Whether the list is open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The list starts open (or not), kept by the row.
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

impl IntoElement for Sources {
    fn into_element(self) -> Element {
        let Self { props, open } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let open = once::use_model(open);
            let is_open = move || open.get().unwrap_or(false);
            let i = Interaction::new();
            let header = div()
                .named("sources-header")
                .interaction(i)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .height(28.0)
                .padding_x(6.0)
                .radius(move || c.get().radius.md)
                .background(move || i.hovered().then(|| c.get().fill))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .cursor(Cursor::Pointer)
                .text_size(13.0)
                .child(
                    div()
                        .named("sources-tiles")
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .child(each(
                            move || (0..data.with(|p| p.sources.len().min(p.max_tiles))).collect::<Vec<usize>>(),
                            |i| *i,
                            move |row| {
                                let at = row.key();
                                let src = Computed::new(move || data.with(|p| p.sources.get(at).cloned()));
                                div()
                                    .margin_left(if at == 0 { 0.0 } else { -3.0 })
                                    .border(1.5)
                                    .border_color(move || c.get().bg)
                                    .radius(move || c.get().radius.xs + 1.5)
                                    .child(letter_tile(
                                        c,
                                        move || {
                                            src.with(|s| {
                                                s.as_ref().map(|s| initial(&s.shown_domain())).unwrap_or_default()
                                            })
                                        },
                                        move || src.with(|s| s.as_ref().and_then(|s| s.favicon.clone())),
                                    ))
                            },
                        )),
                )
                .child(
                    text_bound(move || data.with(SourcesProps::shown_label))
                        .named("sources-label")
                        .font_weight(500)
                        .nowrap(true)
                        .text_color(move || c.get().fg_muted),
                )
                .child(
                    icon(Icon::ChevronDown)
                        .size(14.0)
                        .text_color(move || c.get().fg_subtle)
                        .rotate(move || if is_open() { 180.0 } else { 0.0 })
                        .transition(Properties::TRANSFORM)
                        .duration_ms(motion::DISCLOSE * 1000.0)
                        .ease(motion::EASE_OUT),
                );
            let list = div()
                .named("sources-list")
                .role(Role::List)
                .aria_label("Sources".to_owned())
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .padding_top(6.0)
                .animation(motion::fade_in(motion::DISCLOSE))
                .child(each(
                    move || (0..data.with(|p| p.sources.len())).collect::<Vec<usize>>(),
                    |i| *i,
                    move |row| {
                        let at = row.key();
                        let src = Computed::new(move || data.with(|p| p.sources.get(at).cloned().unwrap_or_default()));
                        source_row(c, at, src, latest)
                    },
                ));
            let shown = Bind::value(move || open.get().unwrap_or(false)).on_change(move |v| open.set(v));
            div().named("sources").text_color(move || c.get().fg).child(collapsible(
                shown,
                CollapsibleOptions::default(),
                move |cx| cx.column([cx.trigger(div().display(Display::Flex).child(header)), cx.content(list)]),
            ))
        })
        .into_element()
    }
}

/// Source `at` of the list: its number, tile and site, title and snippet; a link.
fn source_row(c: ChatcnHandle, at: usize, src: Computed<Source>, latest: Latest<SourcesProps>) -> Div {
    let i = Interaction::new();
    let number = at.saturating_add(1);
    let open = move || {
        let url = src.with(|s| s.url.clone());
        if let Some(f) = latest.now(|p| p.on_open.clone()) {
            let _ = f.call(url);
        }
    };
    let on_key = open;
    div()
        .named("sources-item")
        .role(Role::Link)
        .aria_label(move || Some(format!("Source {number}: {}", src.with(Source::shown_title))))
        .focusable()
        .interaction(i)
        .display(Display::Flex)
        .gap(10.0)
        .padding_x(6.0)
        .padding_y(6.0)
        .radius(move || c.get().radius.md)
        .background(move || i.hovered().then(|| c.get().fill))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .cursor(Cursor::Pointer)
        .on_click(move |_| open())
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) {
                on_key();
                true
            } else {
                false
            }
        })
        .child(
            gui::text(number.to_string())
                .text_size(12.0)
                .tabular_nums(true)
                .width(14.0)
                .padding_top(2.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(3.0)
                .min_width(0.0)
                .flex_grow(1.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .child(letter_tile(
                            c,
                            move || src.with(|s| initial(&s.shown_domain())),
                            move || src.with(|s| s.favicon.clone()),
                        ))
                        .child(
                            text_bound(move || src.with(Source::shown_domain))
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle),
                        ),
                )
                .child(
                    text_bound(move || src.with(Source::shown_title))
                        .named("sources-title")
                        .text_size(14.0)
                        .font_weight(500),
                )
                .child(show(
                    move || src.with(|s| s.snippet.is_some()),
                    move || {
                        text_bound(move || src.with(|s| s.snippet.clone().unwrap_or_default()))
                            .text_size(13.0)
                            .line_height(LineHeight::Px(20.0))
                            .text_color(move || c.get().fg_muted)
                    },
                )),
        )
}
