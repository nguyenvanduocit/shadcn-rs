//! What the Computer use elements share: the kind of a browser action ([`ActionKind`], read by the cursor, the
//! filmstrip and the action log), the screen slot ([`Screen`]), URL and clock text, and a little chrome.

use std::rc::Rc;

use gui::prelude::*;
use gui::{Div, Element, Icon, div, text_bound};

use super::glyphs;
use crate::theme::ChatcnHandle;

/// What an agent did in the browser.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ActionKind {
    /// A click.
    #[default]
    Click,
    /// Text typed into a field.
    Type,
    /// An option picked.
    Select,
    /// The page scrolled.
    Scroll,
    /// A new address.
    Navigate,
    /// A key pressed.
    Key,
    /// The pointer resting on something.
    Hover,
    /// Something dragged.
    Drag,
    /// A pause for the page.
    Wait,
}

impl ActionKind {
    /// Its glyph: each kind has its own, so the kind never rests on the word alone.
    #[must_use]
    pub fn glyph(self) -> Icon {
        match self {
            Self::Click => glyphs::mouse_pointer(),
            Self::Type => crate::composer::glyphs::keyboard(),
            Self::Select => crate::composer::glyphs::list(),
            Self::Scroll => Icon::ArrowUpDown,
            Self::Navigate => Icon::Globe,
            Self::Key => Icon::Command,
            Self::Hover => glyphs::mouse_pointer_click(),
            Self::Drag => glyphs::move_arrows(),
            Self::Wait => crate::chat_layouts::glyphs::hourglass(),
        }
    }

    /// The verb a log line starts with (`Click`, `Type`).
    #[must_use]
    pub const fn verb(self) -> &'static str {
        match self {
            Self::Click => "Click",
            Self::Type => "Type",
            Self::Select => "Select",
            Self::Scroll => "Scroll",
            Self::Navigate => "Go to",
            Self::Key => "Press",
            Self::Hover => "Hover",
            Self::Drag => "Drag",
            Self::Wait => "Wait",
        }
    }
}

/// A screen the element draws its overlay on: a screenshot, a canvas or a mock page, as the caller builds it.
/// Two screens are equal when they are the same slot (`Rc::ptr_eq`), so a props change that keeps the slot keeps
/// the mounted screen.
#[derive(Clone)]
pub struct Screen(Rc<dyn Fn() -> Element>);

impl Screen {
    /// A screen `f` draws.
    #[must_use]
    pub fn new(f: impl Fn() -> Element + 'static) -> Self {
        Self(Rc::new(f))
    }

    /// Build it.
    #[must_use]
    pub fn render(&self) -> Element {
        (self.0)()
    }
}

impl PartialEq for Screen {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Screen {}

impl std::fmt::Debug for Screen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Screen")
    }
}

/// `url` as the host and the rest (`("shop.example", "/cart")`), the scheme and a leading `www.` dropped.
#[must_use]
pub fn split_url(url: &str) -> (String, String) {
    let (authority, rest) = authority(url);
    let host = after_userinfo(authority);
    let host = host.strip_prefix("www.").unwrap_or(host);
    (
        host.to_owned(),
        if rest == "/" { String::new() } else { rest.to_owned() },
    )
}

/// The host of `url` as a browser reads it: past any `user:pass@`, an IPv6 literal kept in its brackets, no port,
/// no trailing dot, lower case.
#[must_use]
pub fn host_of(url: &str) -> String {
    let host = after_userinfo(authority(url).0);
    let host = match host.strip_prefix('[') {
        // An IPv6 literal: its colons are not a port.
        Some(v6) => v6
            .find(']')
            .map_or(host, |end| host.get(..end.saturating_add(2)).unwrap_or(host)),
        None => host.split(':').next().unwrap_or_default(),
    };
    host.trim_end_matches('.').to_ascii_lowercase()
}

/// `url` split into its authority and the rest. The authority ends at the first `/`, `?`, `#` or `\` (a browser
/// reads `\` as `/` in web addresses), so an `@` after any of those is not userinfo.
fn authority(url: &str) -> (&str, &str) {
    let bare = url.split_once("://").map_or(url, |(_, rest)| rest);
    bare.find(['/', '?', '#', '\\'])
        .map_or((bare, ""), |i| bare.split_at(i))
}

/// An authority without its userinfo: everything through the last `@`.
fn after_userinfo(authority: &str) -> &str {
    authority.rsplit_once('@').map_or(authority, |(_, host)| host)
}

/// Milliseconds as `m:ss`.
#[must_use]
pub fn clock_text(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

// The chrome every category shares has one home (observability's parts).
pub(crate) use crate::observability::parts::{col, glyph, panel, row};

/// A site's letter in a small square (the first letter of `name`), hidden from the reader.
pub(crate) fn site_letter(c: ChatcnHandle, name: impl Fn() -> String + 'static) -> Div {
    div()
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .flex_shrink(0.0)
        .size(16.0)
        .radius(move || c.get().radius.xs)
        .background(move || c.get().fill)
        .text_size(9.0)
        .font_weight(700)
        .child(text_bound(move || {
            name()
                .chars()
                .find(|ch| ch.is_alphanumeric())
                .map(|ch| ch.to_uppercase().collect::<String>())
                .unwrap_or_default()
        }))
}

/// A host in ink and the rest of the address muted, on one line.
pub(crate) fn address(c: ChatcnHandle, url: impl Fn() -> String + Clone + 'static) -> Div {
    let rest = url.clone();
    row(0.0)
        .min_width(0.0)
        .overflow(Overflow::Hidden)
        .child(text_bound(move || split_url(&url()).0).nowrap(true))
        .child(
            text_bound(move || split_url(&rest()).1)
                .nowrap(true)
                .truncate(true)
                .text_color(move || c.get().fg_subtle),
        )
}

/// A node the reader hears but the eye does not: a polite live region.
pub(crate) fn announcer(name: &'static str, words: impl Fn() -> String + 'static) -> Div {
    div()
        .named(name)
        .role(gui::Role::Status)
        .aria_live(gui::Live::Polite)
        .position(Position::Absolute)
        .width(1.0)
        .height(1.0)
        .overflow(Overflow::Hidden)
        .opacity(0.0)
        .child(text_bound(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_url_drops_the_scheme_and_keeps_the_path() {
        assert_eq!(
            split_url("https://www.shop.example/cart?x=1"),
            ("shop.example".to_owned(), "/cart?x=1".to_owned())
        );
        assert_eq!(split_url("shop.example/"), ("shop.example".to_owned(), String::new()));
        assert_eq!(host_of("https://Shop.Example:8080/a"), "shop.example");
    }

    #[test]
    fn the_address_shows_the_real_host_not_the_userinfo() {
        assert_eq!(
            split_url("https://shop.example:1@evil.test/pay"),
            ("evil.test".to_owned(), "/pay".to_owned())
        );
        assert_eq!(host_of("https://shop.example:1@evil.test/pay"), "evil.test");
        assert_eq!(host_of("https://evil.test\\@shop.example/"), "evil.test");
        assert_eq!(host_of("https://[2001:DB8::1]:443/"), "[2001:db8::1]");
        assert_eq!(host_of("https://shop.example./"), "shop.example");
    }

    #[test]
    fn clock_text_pads_seconds() {
        assert_eq!(clock_text(64_900), "1:04");
        assert_eq!(clock_text(0), "0:00");
    }
}
