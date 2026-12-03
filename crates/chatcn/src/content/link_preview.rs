//! Link preview: an unfurled link, as a compact row (favicon, title, site) or an expanded card (an image at 1.91:1,
//! the site, title and description). While it loads a static skeleton holds the final layout block for block;
//! without a title, or when unfurling failed, the link stays a plain link.
//!
//! The whole card is one link: one tab stop, one name, Enter opens it. `gui` opens no browser, so the caller's
//! [`LinkPreviewProps::on_open`] does (in a new tab, `noopener noreferrer`, on the web). The element never fetches:
//! the caller passes the metadata it unfurled.

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Div, Element, Icon, ImageSource, NamedKey, Role, div, icon, image, text_bound};

use crate::content::image::Pic;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where an unfurl is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum LinkPreviewState {
    /// Being unfurled: the skeleton.
    Loading,
    /// Unfurled.
    #[default]
    Ready,
    /// It could not be unfurled: the plain link.
    Error,
}

/// A row or a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum LinkPreviewVariant {
    /// Favicon, title and site on one row.
    #[default]
    Compact,
    /// A card with the image, title and description.
    Expanded,
}

/// What a link preview shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct LinkPreviewProps {
    /// The address.
    pub url: Value<String>,
    /// The page's title; without one the plain link shows.
    pub title: Value<Option<String>>,
    /// The page's description.
    pub description: Value<Option<String>>,
    /// The site's name; the domain when `None`.
    pub site_name: Value<Option<String>>,
    /// The site's icon; a globe when `None`.
    pub favicon: Value<Option<ImageSource>>,
    /// The page's image (expanded only).
    pub image: Value<Option<ImageSource>>,
    /// What the image shows.
    pub image_alt: Value<Option<String>>,
    /// Loading, ready or failed.
    pub state: Value<LinkPreviewState>,
    /// Row or card.
    pub variant: Value<LinkPreviewVariant>,
    /// Open the address (the app opens it in a new tab or the browser).
    pub on_open: Option<Callback<String>>,
}

impl Default for LinkPreviewProps {
    fn default() -> Self {
        Self {
            url: Value::Fixed(String::new()),
            title: Value::Fixed(None),
            description: Value::Fixed(None),
            site_name: Value::Fixed(None),
            favicon: Value::Fixed(None),
            image: Value::Fixed(None),
            image_alt: Value::Fixed(None),
            state: Value::Fixed(LinkPreviewState::Ready),
            variant: Value::Fixed(LinkPreviewVariant::Compact),
            on_open: None,
        }
    }
}

impl LinkPreviewProps {
    value_setters!(
        /// Set [`url`](Self::url): a value or a closure.
        url: String,
        /// Set [`title`](Self::title): a value or a closure.
        title: Option<String>,
        /// Set [`description`](Self::description): a value or a closure.
        description: Option<String>,
        /// Set [`site_name`](Self::site_name): a value or a closure.
        site_name: Option<String>,
        /// Set [`favicon`](Self::favicon): a value or a closure.
        favicon: Option<ImageSource>,
        /// Set [`image`](Self::image): a value or a closure.
        image: Option<ImageSource>,
        /// Set [`image_alt`](Self::image_alt): a value or a closure.
        image_alt: Option<String>,
        /// Set [`state`](Self::state): a value or a closure.
        state: LinkPreviewState,
        /// Set [`variant`](Self::variant): a value or a closure.
        variant: LinkPreviewVariant,
    );

    /// Set [`on_open`](Self::on_open): `f(url)`.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }
}

/// `https://www.w3.org/WAI/…` as `w3.org`.
#[must_use]
pub fn domain_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    host.strip_prefix("www.").unwrap_or(host).to_lowercase()
}

/// What the link shows as: a skeleton, the plain link, or the preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Skeleton(LinkPreviewVariant),
    Plain,
    Preview(LinkPreviewVariant),
}

/// A link preview.
#[must_use]
pub fn link_preview(props: LinkPreviewProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let p = props.clone();
        let look = move || {
            let variant = crate::read(&p.variant);
            match crate::read(&p.state) {
                LinkPreviewState::Loading => Look::Skeleton(variant),
                LinkPreviewState::Error => Look::Plain,
                LinkPreviewState::Ready if crate::read(&p.title).is_none() => Look::Plain,
                LinkPreviewState::Ready => Look::Preview(variant),
            }
        };
        let i = Interaction::new();
        let url = props.url.clone();
        let label = {
            let p = props.clone();
            move || {
                let domain = domain_of(&crate::read(&p.url));
                Some(match crate::read(&p.state) {
                    LinkPreviewState::Loading => format!("{domain}, loading"),
                    _ => match crate::read(&p.title) {
                        Some(t) => format!("{t}, {domain} (opens in a new tab)"),
                        None => format!("{} (opens in a new tab)", crate::read(&p.url)),
                    },
                })
            }
        };
        let on_open = props.on_open.clone();
        let open = move || {
            if let Some(f) = &on_open {
                let _ = f.call(crate::read(&url));
            }
        };
        let key_open = open.clone();
        let view = props;
        div()
            .named("link-preview")
            .interaction(i)
            .role(Role::Link)
            .focusable()
            .aria_label(label)
            .cursor(Cursor::Pointer)
            .radius(move || c.get().radius.lg)
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| open())
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Enter) {
                    key_open();
                    true
                } else {
                    false
                }
            })
            .child(dynamic_view(look, move |l| match l {
                Look::Plain => plain(c, &view, i),
                Look::Skeleton(v) => skeleton(c, *v),
                Look::Preview(LinkPreviewVariant::Compact) => compact(c, &view, i),
                Look::Preview(LinkPreviewVariant::Expanded) => expanded(c, &view, i),
            }))
    })
    .into_element()
}

/// The card's frame: a hairline and a fill that warm on hover over 150 ms; it never lifts.
fn frame(c: ChatcnHandle, i: Interaction) -> Div {
    div()
        .border(1.0)
        .border_color(move || {
            if i.hovered() {
                c.get().border_hover
            } else {
                c.get().border
            }
        })
        .background(move || if i.hovered() { c.get().fill } else { c.get().card })
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .radius(move || c.get().radius.lg)
        .overflow(Overflow::Hidden)
}

fn plain(c: ChatcnHandle, p: &LinkPreviewProps, i: Interaction) -> Div {
    let url = p.url.clone();
    div()
        .named("link-preview-plain")
        .inline(true)
        .text_size(14.0)
        .text_color(move || c.get().fg)
        .child(
            text_bound(move || crate::read(&url))
                .underline(true)
                .underline_offset(3.0)
                .text_color(move || if i.hovered() { c.get().fg_muted } else { c.get().fg }),
        )
}

/// The favicon, or a globe.
fn favicon(c: ChatcnHandle, p: &LinkPreviewProps) -> Div {
    let fav = p.favicon.clone();
    div()
        .named("link-preview-favicon")
        .size(16.0)
        .flex_shrink(0.0)
        .radius(3.0)
        .overflow(Overflow::Hidden)
        .icon_size(14.0)
        .text_color(move || c.get().fg_subtle)
        .child(dynamic_view(
            move || Pic(crate::read(&fav)),
            |pic| match &pic.0 {
                Some(src) => image(src.clone()).size(16.0).into_element(),
                None => icon(Icon::Globe).into_element(),
            },
        ))
}

fn site(p: &LinkPreviewProps) -> impl Fn() -> String + 'static {
    let site_name = p.site_name.clone();
    let url = p.url.clone();
    move || crate::read(&site_name).unwrap_or_else(|| domain_of(&crate::read(&url)))
}

fn compact(c: ChatcnHandle, p: &LinkPreviewProps, i: Interaction) -> Div {
    let title = p.title.clone();
    frame(c, i)
        .named("link-preview-compact")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .padding_x(12.0)
        .height(52.0)
        .max_width(420.0)
        .child(favicon(c, p))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .min_width(0.0)
                .flex_grow(1.0)
                .child(
                    text_bound(move || crate::read(&title).unwrap_or_default())
                        .named("link-preview-title")
                        .font_weight(500)
                        .text_size(14.0)
                        .truncate(true)
                        .nowrap(true)
                        .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(site(p))
                        .named("link-preview-site")
                        .text_size(12.0)
                        .truncate(true)
                        .nowrap(true)
                        .text_color(move || c.get().fg_muted),
                ),
        )
        .child(
            icon(Icon::ArrowUpRight)
                .aria_hidden(true)
                .size(14.0)
                .text_color(move || c.get().fg_subtle),
        )
}

fn expanded(c: ChatcnHandle, p: &LinkPreviewProps, i: Interaction) -> Div {
    let title = p.title.clone();
    let description = p.description.clone();
    let has_description = p.description.clone();
    let picture = p.image.clone();
    let alt = p.image_alt.clone();
    frame(c, i)
        .named("link-preview-expanded")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .max_width(420.0)
        .child(dynamic_view(
            move || Pic(crate::read(&picture)),
            move |pic| match &pic.0 {
                Some(src) => {
                    let alt = alt.clone();
                    div()
                        .named("link-preview-image")
                        .role(Role::Image)
                        .aria_label(move || crate::read(&alt))
                        .width(pct(100.0))
                        .aspect_ratio(1.91)
                        .background(move || c.get().inset)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(image(src.clone()).size(pct(100.0)))
                        .into_element()
                }
                None => div().into_element(),
            },
        ))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .padding(12.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .child(favicon(c, p))
                        .child(
                            text_bound(site(p))
                                .named("link-preview-site")
                                .text_size(12.0)
                                .truncate(true)
                                .nowrap(true)
                                .text_color(move || c.get().fg_muted),
                        ),
                )
                .child(
                    text_bound(move || crate::read(&title).unwrap_or_default())
                        .named("link-preview-title")
                        .font_weight(500)
                        .text_size(14.0)
                        .line_clamp(2)
                        .text_color(move || c.get().fg),
                )
                .child(gui::component::show(
                    move || crate::read(&has_description).is_some(),
                    move || {
                        let description = description.clone();
                        text_bound(move || crate::read(&description).unwrap_or_default())
                            .named("link-preview-description")
                            .text_size(13.0)
                            .line_clamp(2)
                            .text_color(move || c.get().fg_muted)
                    },
                )),
        )
}

/// The final layout in quiet blocks, still: no shimmer, no pulse.
fn skeleton(c: ChatcnHandle, v: LinkPreviewVariant) -> Div {
    let block = move |w: f32, h: f32| {
        div()
            .named("link-preview-skeleton-block")
            .width(w)
            .max_width(pct(100.0))
            .height(h)
            .radius(move || c.get().radius.sm)
            .background(move || c.get().fill)
    };
    let i = Interaction::new();
    match v {
        LinkPreviewVariant::Compact => frame(c, i)
            .named("link-preview-skeleton")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(10.0)
            .padding_x(12.0)
            .height(52.0)
            .max_width(420.0)
            .child(block(16.0, 16.0))
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(6.0)
                    .flex_grow(1.0)
                    .child(block(220.0, 12.0))
                    .child(block(120.0, 10.0)),
            ),
        LinkPreviewVariant::Expanded => frame(c, i)
            .named("link-preview-skeleton")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .max_width(420.0)
            .child(
                div()
                    .width(pct(100.0))
                    .aspect_ratio(1.91)
                    .background(move || c.get().fill),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .padding(12.0)
                    .child(block(100.0, 10.0))
                    .child(block(280.0, 14.0))
                    .child(block(340.0, 10.0))
                    .child(block(240.0, 10.0)),
            ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_domain_drops_scheme_www_and_path() {
        assert_eq!(domain_of("https://www.w3.org/WAI/ARIA/apg/"), "w3.org");
        assert_eq!(domain_of("http://user@Example.com:8080?q"), "example.com:8080");
        assert_eq!(domain_of("docs.rs"), "docs.rs");
    }
}
