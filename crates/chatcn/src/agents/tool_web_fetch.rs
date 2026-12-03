//! Web fetch tool: a page fetch as a tool call. The host and path in the header (with the HTTP status when it is
//! not 2xx), then the page's title and address and an excerpt of what the agent read, clamped to six lines.

use gui::component::show;
use gui::prelude::*;
use gui::{Callback, Computed, Element, Icon, NamedKey, Role, div, text_bound};

use crate::Json;
use crate::agents::parts::{Latest, initial, letter_tile};
use crate::agents::renderers::{ToolKind, ToolRenderers, int_field, text_field, tool_builder, tool_setters};
use crate::agents::tool_call::ToolCallProps;
use crate::content::domain_of;
use crate::contract::ToolDisplayState;
use crate::theme::ChatcnHandle;

/// The tool names the web fetch renderer draws.
pub const TOOL_WEB_FETCH_NAMES: &[&str] = &["web_fetch", "fetch_url", "fetch", "read_url", "browse", "open_url"];

/// What a fetch call shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ToolWebFetchProps {
    /// The address; its host and path go in the header.
    pub url: String,
    /// The fetched page's title.
    pub page_title: Option<String>,
    /// What the agent read; clamped to six lines.
    pub excerpt: Option<String>,
    /// The HTTP status; shown in the header when not 2xx.
    pub status: Option<u16>,
    /// The page's title pressed: its url.
    pub on_open: Option<Callback<String>>,
    /// The lifecycle it shares with a tool call: state, approval, decision, error, timing, variant, handlers.
    pub call: ToolCallProps,
}

impl ToolWebFetchProps {
    setters!(url: String, page_title: Option<String>, excerpt: Option<String>, status: Option<u16>);
    tool_setters!();

    /// A fetch of `url` in `state`.
    #[must_use]
    pub fn new(url: impl Into<String>, state: ToolDisplayState) -> Self {
        Self {
            url: url.into(),
            call: ToolCallProps::new("web_fetch", state),
            ..Self::default()
        }
    }

    /// Set [`on_open`](Self::on_open): `f(url)`.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }

    /// A fetch from its tool call props: `url` from the input; the output a string (the excerpt) or
    /// `{ title, content | text | excerpt, status }`.
    #[must_use]
    pub fn from_call(call: &ToolCallProps) -> Self {
        let input = call.input_so_far();
        let out = call.output.as_ref();
        let (page_title, excerpt, status) = match out {
            Some(Json::String(s)) => (None, Some(s.clone()), None),
            Some(_) => (
                text_field(out, &["title", "page_title"]),
                text_field(out, &["content", "text", "excerpt", "markdown"]),
                int_field(out, &["status", "status_code"]).and_then(|s| u16::try_from(s).ok()),
            ),
            None => (None, None, None),
        };
        Self {
            url: text_field(input.as_ref(), &["url", "href", "link"]).unwrap_or_default(),
            page_title,
            excerpt,
            status,
            on_open: None,
            call: call.clone(),
        }
    }
}

/// `https://host/path?q` as `host/path`.
fn host_path(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    rest.trim_end_matches('/').to_owned()
}

impl ToolKind for ToolWebFetchProps {
    fn call(&self) -> ToolCallProps {
        let mut p = self.call.clone();
        if p.name.is_empty() {
            p.name = "web_fetch".to_owned();
        }
        p.title = Some(if p.state.is_running() { "Reading" } else { "Read" }.to_owned());
        p.detail = Some(host_path(&self.url));
        p.icon = Some(Icon::Globe);
        p
    }

    fn meta(c: ChatcnHandle, data: Computed<Self>) -> Option<Element> {
        Some(
            text_bound(move || {
                data.with(|p| {
                    p.status
                        .filter(|s| !(200..300).contains(s))
                        .map(|s| format!("HTTP {s}"))
                        .unwrap_or_default()
                })
            })
            .named("tool-web-fetch-status")
            .text_color(move || c.get().fg_subtle)
            .into_element(),
        )
    }

    fn view(c: ChatcnHandle, data: Computed<Self>, latest: Latest<Self>) -> Element {
        let open = move || {
            let url = data.with(|p| p.url.clone());
            if let Some(f) = latest.now(|p| p.on_open.clone()) {
                let _ = f.call(url);
            }
        };
        let on_key = open;
        let i = Interaction::new();
        div()
            .named("tool-web-fetch")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(show(
                move || data.with(|p| p.page_title.is_some()),
                move || {
                    div()
                        .named("tool-web-fetch-page")
                        .role(Role::Link)
                        .aria_label(move || data.with(|p| p.page_title.clone()))
                        .focusable()
                        .interaction(i)
                        .cursor(Cursor::Pointer)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| open())
                        .on_key_down(move |ev| {
                            if ev.is(NamedKey::Enter) {
                                on_key();
                                true
                            } else {
                                false
                            }
                        })
                        .child(letter_tile(
                            c,
                            move || data.with(|p| initial(&domain_of(&p.url))),
                            || None,
                        ))
                        .child(
                            text_bound(move || data.with(|p| p.page_title.clone().unwrap_or_default()))
                                .named("tool-web-fetch-title")
                                .font_weight(500)
                                .text_size(13.0)
                                .underline(move || i.hovered()),
                        )
                },
            ))
            .child(
                text_bound(move || data.with(|p| p.url.clone()))
                    .font_family(move || c.mono())
                    .text_size(12.0)
                    .truncate(true)
                    .text_color(move || c.get().fg_subtle),
            )
            .child(show(
                move || data.with(|p| p.excerpt.as_deref().is_some_and(|e| !e.is_empty())),
                move || {
                    div()
                        .named("tool-web-fetch-excerpt")
                        .padding_x(12.0)
                        .padding_y(10.0)
                        .radius(move || c.get().radius.md)
                        .background(move || c.get().inset)
                        .text_size(13.0)
                        .line_height(LineHeight::Px(20.0))
                        .text_color(move || c.get().fg_muted)
                        .child(text_bound(move || data.with(|p| p.excerpt.clone().unwrap_or_default())).line_clamp(6))
                },
            ))
            .into_element()
    }
}

tool_builder!(
    ToolWebFetch,
    ToolWebFetchProps,
    tool_web_fetch,
    tool_web_fetch_part,
    "web fetch call"
);

/// The web fetch renderer under every name in [`TOOL_WEB_FETCH_NAMES`].
#[must_use]
pub fn tool_web_fetch_renderers() -> ToolRenderers {
    ToolRenderers::new().with_names(TOOL_WEB_FETCH_NAMES, |s| tool_web_fetch_part(move || s.get()))
}
