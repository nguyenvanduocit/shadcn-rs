//! Branch navigator: moves between the versions of an edited message or a regenerated reply. Previous, `2 / 3`,
//! next; a spinner by the count while a new version generates. Nothing below two versions.
//!
//! The group is named "Version 2 of 3" and its buttons "Previous version" and "Next version". The ends stay
//! focusable (`aria-disabled`), so focus never drops off a button that reached the end. Left and right move while
//! focus is inside (mirrored right to left), Home and End go to the first and last. The count uses tabular figures,
//! so the control never changes width. It does not animate.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Element, Icon, Model, NamedKey, Role, Signal, div, text_bound};

use crate::conversation::parts::{glyph, icon_button};
use crate::theme::use_chatcn;

/// A branch navigator being built: the index is the caller's (`index`) or its own (`default_index`, the newest
/// when neither is given).
#[must_use]
pub struct BranchNavigator {
    count: Value<usize>,
    index: Bind<usize>,
    newest: bool,
    pending: Value<bool>,
    noun: String,
}

/// A navigator over `count` versions (a value or a closure).
pub fn branch_navigator<M>(count: impl IntoValue<usize, M>) -> BranchNavigator {
    BranchNavigator {
        count: count.into_value(),
        index: Bind::default_value(0),
        newest: true,
        pending: Value::Fixed(false),
        noun: "version".to_owned(),
    }
}

impl BranchNavigator {
    /// The index (0-based) is the caller's, both ways.
    pub fn index(mut self, index: impl Into<Model<usize>>) -> Self {
        self.index = self.index.with_model(index);
        self.newest = false;
        self
    }

    /// The index is the caller's plain value (a closure follows it); a move only calls [`Self::on_index_change`].
    pub fn index_value<M>(mut self, index: impl IntoValue<usize, M>) -> Self {
        self.index = self.index.with_value(index);
        self.newest = false;
        self
    }

    /// The index starts at `index`, kept by the navigator.
    pub fn default_index(mut self, index: usize) -> Self {
        self.index = self.index.with_default(index);
        self.newest = false;
        self
    }

    /// Hears every move.
    pub fn on_index_change(mut self, f: impl Into<Callback<usize>>) -> Self {
        self.index = self.index.on_change(f);
        self
    }

    /// A new version is generating: a spinner by the count (a value or a closure).
    pub fn pending<M>(mut self, pending: impl IntoValue<bool, M>) -> Self {
        self.pending = pending.into_value();
        self
    }

    /// The word in its labels ("version", "reply").
    pub fn noun(mut self, noun: impl Into<String>) -> Self {
        self.noun = noun.into();
        self
    }
}

/// `word` with its first letter upper case.
fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

impl IntoElement for BranchNavigator {
    fn into_element(self) -> Element {
        let Self {
            count,
            index,
            newest,
            pending,
            noun,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let dir = ::primitives::direction::use_direction(None);
            let model = once::use_model(index);
            // Uncontrolled with no default: the newest version until the reader moves.
            let moved = Signal::new(!newest || model.is_controlled());
            let count_of = count.clone();
            let total = move || crate::read(&count_of);
            let current = {
                let total = total.clone();
                move || {
                    let n = total();
                    let last = n.saturating_sub(1);
                    if moved.get() {
                        model.get().unwrap_or(last).min(last)
                    } else {
                        last
                    }
                }
            };
            let go = {
                let (total, current) = (total.clone(), current.clone());
                move |to: usize| {
                    let last = gui::untrack(&total).saturating_sub(1);
                    let to = to.min(last);
                    if to != gui::untrack(&current) {
                        moved.set(true);
                        model.set(to);
                    }
                }
            };
            let total_seen = total.clone();
            show(
                move || total_seen() >= 2,
                move || {
                    let (total, current, go) = (total.clone(), current.clone(), go.clone());
                    let noun = noun.clone();
                    let pending = pending.clone();
                    let label_noun = capital(&noun);
                    let group_label = {
                        let (total, current) = (total.clone(), current.clone());
                        move || Some(format!("{label_noun} {} of {}", current().saturating_add(1), total()))
                    };
                    let at_start = {
                        let current = current.clone();
                        move || current() == 0
                    };
                    let at_end = {
                        let (total, current) = (total.clone(), current.clone());
                        move || current().saturating_add(1) >= total()
                    };
                    let (prev_noun, next_noun) = (format!("Previous {noun}"), format!("Next {noun}"));
                    let key_go = go.clone();
                    let key_total = total.clone();
                    let key_current = current.clone();
                    let prev = {
                        let (go, current) = (go.clone(), current.clone());
                        move |_: &gui::ClickEvent| go(gui::untrack(&current).saturating_sub(1))
                    };
                    let next = {
                        let current = current.clone();
                        move |_: &gui::ClickEvent| go(gui::untrack(&current).saturating_add(1))
                    };
                    let shown_index = current;
                    let shown_total = total;
                    div()
                        .named("branch-navigator")
                        .role(Role::Group)
                        .aria_label(group_label)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .height(28.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                        .on_key_down(move |ev| {
                            let rtl = dir.get() == gui::Direction::Rtl;
                            let now = gui::untrack(&key_current);
                            let last = gui::untrack(&key_total).saturating_sub(1);
                            let (back, forth) = if rtl {
                                (NamedKey::ArrowRight, NamedKey::ArrowLeft)
                            } else {
                                (NamedKey::ArrowLeft, NamedKey::ArrowRight)
                            };
                            if ev.is(back) {
                                key_go(now.saturating_sub(1));
                            } else if ev.is(forth) {
                                key_go(now.saturating_add(1));
                            } else if ev.is(NamedKey::Home) {
                                key_go(0);
                            } else if ev.is(NamedKey::End) {
                                key_go(last);
                            } else {
                                return false;
                            }
                            true
                        })
                        .child(
                            icon_button(
                                c,
                                "branch-navigator-previous",
                                24.0,
                                move || prev_noun.clone(),
                                glyph(Icon::ChevronLeft),
                            )
                            .unavailable(at_start.clone())
                            .opacity(move || if at_start() { 0.4 } else { 1.0 })
                            .on_click(prev),
                        )
                        .child(
                            div()
                                .named("branch-navigator-count")
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(4.0)
                                .padding_x(4.0)
                                .tabular_nums(true)
                                .child(
                                    text_bound(move || shown_index().saturating_add(1).to_string())
                                        .text_color(move || c.get().fg_muted),
                                )
                                .child(gui::text("/").text_color(move || c.get().fg_faint))
                                .child(text_bound(move || shown_total().to_string()))
                                .child(show(
                                    move || crate::read(&pending),
                                    || shadcn::spinner().size(12.0).named("branch-navigator-pending"),
                                )),
                        )
                        .child(
                            icon_button(
                                c,
                                "branch-navigator-next",
                                24.0,
                                move || next_noun.clone(),
                                glyph(Icon::ChevronRight),
                            )
                            .unavailable(at_end.clone())
                            .opacity(move || if at_end() { 0.4 } else { 1.0 })
                            .on_click(next),
                        )
                },
            )
        })
        .into_element()
    }
}
