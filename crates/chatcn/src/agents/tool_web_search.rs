//! Web search tool: a web search as a tool call. The query and the result count in the header, the results as a
//! quiet list (a letter tile, the title, the site and the snippet), the first few with Show all for the rest.
//! Each result is a link a press or Enter opens (through `on_open`).

use gui::component::{each, show};
use gui::prelude::*;
use gui::{Callback, Computed, Element, NamedKey, Role, Signal, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::Json;
use crate::agents::glyphs;
use crate::agents::parts::{Latest, initial, letter_tile};
use crate::agents::renderers::{ToolKind, ToolRenderers, field, text_field, tool_builder, tool_setters};
use crate::agents::sources::Source;
use crate::agents::tool_call::ToolCallProps;
use crate::contract::ToolDisplayState;
use crate::theme::ChatcnHandle;

/// The tool names the web search renderer draws.
pub const TOOL_WEB_SEARCH_NAMES: &[&str] = &["web_search", "search_web", "google_search", "brave_search"];

/// What a web search call shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ToolWebSearchProps {
    /// The query, in the header.
    pub query: String,
    /// The results.
    pub results: Vec<Source>,
    /// Results shown before Show all. Five by default.
    pub initial_count: usize,
    /// A result pressed: its url.
    pub on_open: Option<Callback<String>>,
    /// The lifecycle it shares with a tool call: state, approval, decision, error, timing, variant, handlers.
    pub call: ToolCallProps,
}

impl Default for ToolWebSearchProps {
    fn default() -> Self {
        Self {
            query: String::new(),
            results: Vec::new(),
            initial_count: 5,
            on_open: None,
            call: ToolCallProps::new("web_search", ToolDisplayState::OutputAvailable),
        }
    }
}

impl ToolWebSearchProps {
    setters!(query: String, results: Vec<Source>, initial_count: usize);
    tool_setters!();

    /// A search for `query` in `state`.
    #[must_use]
    pub fn new(query: impl Into<String>, state: ToolDisplayState) -> Self {
        Self {
            query: query.into(),
            call: ToolCallProps::new("web_search", state),
            ..Self::default()
        }
    }

    /// Set [`on_open`](Self::on_open): `f(url)`.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }

    /// A search from its tool call props: `query` from the input; the results from `{ results: [...] }` or a bare
    /// array, each with `url` or `link`, `title`, and `snippet` or `description`.
    #[must_use]
    pub fn from_call(call: &ToolCallProps) -> Self {
        let input = call.input_so_far();
        let list = match call.output.as_ref() {
            Some(Json::Array(a)) => Some(a),
            Some(o) => field(Some(o), &["results", "items", "web"]).and_then(Json::as_array),
            None => None,
        };
        let results = list
            .map(|a| {
                a.iter()
                    .filter_map(|r| {
                        let r = Some(r);
                        let url = text_field(r, &["url", "link", "href"])?;
                        Some(Source {
                            url,
                            title: text_field(r, &["title", "name"]),
                            snippet: text_field(r, &["snippet", "description", "content"]),
                            ..Source::default()
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            query: text_field(input.as_ref(), &["query", "q", "search"]).unwrap_or_default(),
            results,
            call: call.clone(),
            ..Self::default()
        }
    }
}

impl ToolKind for ToolWebSearchProps {
    fn call(&self) -> ToolCallProps {
        let mut p = self.call.clone();
        if p.name.is_empty() {
            p.name = "web_search".to_owned();
        }
        p.title = Some(
            if p.state.is_running() {
                "Searching the web"
            } else {
                "Searched the web"
            }
            .to_owned(),
        );
        p.detail = Some(self.query.clone());
        p.icon = Some(glyphs::zoom_in());
        p
    }

    fn meta(c: ChatcnHandle, data: Computed<Self>) -> Option<Element> {
        Some(
            text_bound(move || {
                data.with(|p| match p.results.len() {
                    0 => String::new(),
                    1 => "1 result".to_owned(),
                    n => format!("{n} results"),
                })
            })
            .named("tool-web-search-count")
            .text_color(move || c.get().fg_subtle)
            .into_element(),
        )
    }

    fn view(c: ChatcnHandle, data: Computed<Self>, latest: Latest<Self>) -> Element {
        let all = Signal::new(false);
        let shown = move || {
            data.with(|p| {
                if all.get() {
                    p.results.len()
                } else {
                    p.results.len().min(p.initial_count)
                }
            })
        };
        div()
            .named("tool-web-search")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(2.0)
            .child(
                div()
                    .role(Role::List)
                    .aria_label("Results".to_owned())
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(each(
                        move || (0..shown()).collect::<Vec<usize>>(),
                        |i| *i,
                        move |row| {
                            let at = row.key();
                            let src =
                                Computed::new(move || data.with(|p| p.results.get(at).cloned().unwrap_or_default()));
                            result_row(c, src, move |url| {
                                if let Some(f) = latest.now(|p| p.on_open.clone()) {
                                    let _ = f.call(url);
                                }
                            })
                        },
                    )),
            )
            .child(show(
                move || !all.get() && data.with(|p| p.results.len() > p.initial_count),
                move || {
                    div().child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("tool-web-search-all")
                            .child(text_bound(move || {
                                data.with(|p| format!("Show all {}", p.results.len()))
                            }))
                            .on_click(move |_| all.set(true)),
                    )
                },
            ))
            .into_element()
    }
}

/// One result: tile, title and site on a line, the snippet under; a link.
pub(crate) fn result_row(c: ChatcnHandle, src: Computed<Source>, open: impl Fn(String) + Clone + 'static) -> gui::Div {
    let i = Interaction::new();
    let on_key = open.clone();
    div()
        .named("tool-web-search-result")
        .role(Role::Link)
        .aria_label(move || Some(src.with(Source::shown_title)))
        .focusable()
        .interaction(i)
        .display(Display::Flex)
        .gap(10.0)
        .padding_x(6.0)
        .padding_y(5.0)
        .margin_x(-6.0)
        .radius(move || c.get().radius.md)
        .background(move || i.hovered().then(|| c.get().fill))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .cursor(Cursor::Pointer)
        .on_click(move |_| open(src.with(|s| s.url.clone())))
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) {
                on_key(src.with(|s| s.url.clone()));
                true
            } else {
                false
            }
        })
        .child(div().padding_top(2.0).child(letter_tile(
            c,
            move || src.with(|s| initial(&s.shown_domain())),
            move || src.with(|s| s.favicon.clone()),
        )))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .min_width(0.0)
                .flex_grow(1.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Baseline)
                        .gap(8.0)
                        .child(
                            text_bound(move || src.with(Source::shown_title))
                                .named("tool-web-search-title")
                                .font_weight(500)
                                .text_size(13.0)
                                .text_color(move || c.get().fg),
                        )
                        .child(
                            text_bound(move || src.with(Source::shown_domain))
                                .text_size(12.0)
                                .nowrap(true)
                                .text_color(move || c.get().fg_subtle),
                        ),
                )
                .child(show(
                    move || src.with(|s| s.snippet.is_some()),
                    move || {
                        text_bound(move || src.with(|s| s.snippet.clone().unwrap_or_default()))
                            .text_size(12.0)
                            .line_height(LineHeight::Px(18.0))
                            .line_clamp(2)
                            .text_color(move || c.get().fg_muted)
                    },
                )),
        )
}

tool_builder!(
    ToolWebSearch,
    ToolWebSearchProps,
    tool_web_search,
    tool_web_search_part,
    "web search call"
);

/// The web search renderer under every name in [`TOOL_WEB_SEARCH_NAMES`].
#[must_use]
pub fn tool_web_search_renderers() -> ToolRenderers {
    ToolRenderers::new().with_names(TOOL_WEB_SEARCH_NAMES, |s| tool_web_search_part(move || s.get()))
}
