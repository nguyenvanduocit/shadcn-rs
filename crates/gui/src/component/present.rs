//! A presentation context: a part of the window that presents something
//! over itself and is blocked while it does (Flutter's nested `Navigator`
//! shown into with `useRootNavigator: false`, UIKit's
//! `definesPresentationContext`, a sheet on one tab of a window).
//!
//! The window is the outermost context: a modal dialog on a deferred layer
//! presents over all of it. [`present`] makes a smaller one, so a decision
//! about one part of the window blocks that part alone and the rest still
//! works.
//!
//! - What it presents is laid out over the context's box, after its
//!   content, in the main tree: it needs no layer, for it covers nothing
//!   outside the box it belongs to.
//! - While it presents, the content is inert: no pointer, wheel, focus or
//!   Tab reaches it, and assistive technology skips it.
//! - A layer the presented part declares ([`crate::Layer`], a dialog's
//!   focus scope and dismissal) is a part of the page, not of the window:
//!   Escape reaches it only while focus is inside it (ADR-0024's Escape).

use std::fmt::Debug;

use super::control::dynamic_view;
use crate::element::{Div, IntoElement, div};
use crate::style::{Display, FlexDirection, Position, pct};
use crate::styled::Styled;

/// `content`, and over it, while `which()` gives `Some(k)`, `view(&k)`
/// filling the context's box; `content` is inert meanwhile. `view` mounts
/// again only when the key changes, as [`dynamic_view`]'s does. The
/// context lays `content` out as a column filling it; size the returned
/// node as the place it fills.
#[track_caller]
pub fn present<K, E>(
    content: impl IntoElement,
    which: impl Fn() -> Option<K> + Clone + 'static,
    view: impl Fn(&K) -> E + 'static,
) -> Div
where
    K: Clone + Eq + Debug + 'static,
    E: IntoElement,
{
    let presenting = {
        let which = which.clone();
        move || which().is_some()
    };
    div()
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .size(pct(100.0))
                .inert(presenting)
                .child(content),
        )
        .child(dynamic_view(which, move |k: &Option<K>| {
            k.as_ref().map(|k| {
                div()
                    .position(Position::Absolute)
                    .inset(0.0)
                    .child(view(k))
            })
        }))
}
