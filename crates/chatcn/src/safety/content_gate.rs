//! A sensitive content gate: the content covered and blurred, the reason and who covered it, and a choice to view.
//!
//! The cover blurs the content itself (a backdrop over it, the content scaled 8% so soft edges never show), and the
//! content is inert until the person chooses View: no tab stops or clicks behind the cover, nothing read aloud. Keep
//! hidden is a real choice: the cover dims to one line with Show anyway. Viewed content gets Hide again. View clears
//! the blur and the scale over 280 ms; under reduced motion only the fade. The cover is a region named by the reason.

use gui::component::{after_layout, dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Element, FocusHandle, Icon, Role, Signal, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{col, glyph, row};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// Where a gate stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ContentGateState {
    /// Covered, waiting for a choice.
    #[default]
    Pending,
    /// Viewed.
    Shown,
    /// Kept hidden.
    Hidden,
}

/// The gate's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ContentGateSize {
    /// Small.
    Sm,
    /// The default.
    #[default]
    Md,
}

/// The buttons' words, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ContentGateLabels {
    /// View.
    pub view: String,
    /// Keep hidden.
    pub keep_hidden: String,
    /// Show anyway, once kept hidden.
    pub show_anyway: String,
    /// Hide again, once viewed.
    pub hide_again: String,
    /// The kept hidden line's prefix.
    pub hidden: String,
}

impl Default for ContentGateLabels {
    fn default() -> Self {
        Self {
            view: "View".to_owned(),
            keep_hidden: "Keep hidden".to_owned(),
            show_anyway: "Show anyway".to_owned(),
            hide_again: "Hide again".to_owned(),
            hidden: "Hidden".to_owned(),
        }
    }
}

/// What a content gate shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct ContentGateProps {
    /// What is covered, plainly.
    pub reason: String,
    /// Who or what covered it.
    pub source: Option<String>,
    /// Its size.
    pub size: ContentGateSize,
    /// The words.
    pub labels: ContentGateLabels,
}

impl ContentGateProps {
    /// A gate over content that is `reason`.
    #[must_use]
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            ..Self::default()
        }
    }

    setters!(reason: String, source: Option<String>, size: ContentGateSize, labels: ContentGateLabels);
}

/// A content gate being built: the state is the caller's (`state`) or its own (`default_state`); the covered
/// content is its child.
#[must_use]
pub struct ContentGate {
    props: Value<ContentGateProps>,
    state: Bind<ContentGateState>,
    content: Option<Element>,
}

/// A gate over content: `content_gate(ContentGateProps::new("Close up of a large predator")).child(photo)`.
pub fn content_gate<M>(props: impl IntoValue<ContentGateProps, M>) -> ContentGate {
    ContentGate {
        props: props.into_value(),
        state: Bind::default(),
        content: None,
    }
}

impl ContentGate {
    bind_setters!(state: ContentGateState, state, state_value, default_state, on_state_change);

    /// The covered content.
    pub fn child(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_element());
        self
    }
}

/// How long the reveal takes, seconds.
pub const REVEAL: f32 = 0.28;

impl IntoElement for ContentGate {
    fn into_element(self) -> Element {
        let Self { props, state, content } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || read(&props));
            let state = once::use_model(state);
            let now = Computed::new(move || state.get().unwrap_or_default());
            let covered = Computed::new(move || now.get() != ContentGateState::Shown);
            // A choice moves focus to what the new state offers; the state at mount does not.
            let chose = Signal::new(false);
            let choose = move |to: ContentGateState| {
                chose.set(true);
                state.set(to);
            };
            let sm = Computed::new(move || data.with(|p| p.size) == ContentGateSize::Sm);
            col(0.0)
                .named("content-gate")
                .position(Position::Relative)
                .min_height(move || {
                    if covered.get() {
                        if sm.get() { 112.0 } else { 132.0 }
                    } else {
                        0.0
                    }
                })
                .radius(move || c.get().radius.lg)
                .background(move || Some(c.get().card))
                .text_color(move || c.get().fg)
                .overflow(Overflow::Hidden)
                .child(
                    div()
                        .named("content-gate-content")
                        .inert(move || covered.get())
                        .aria_hidden(move || covered.get())
                        .scale(move || if covered.get() { 1.08 } else { 1.0 })
                        .transition(Properties::TRANSFORM)
                        .duration_ms(move || if motion::reduced() { 0.0 } else { REVEAL * 1000.0 })
                        .ease(motion::EASE_OUT)
                        .children(content),
                )
                .child(show(
                    move || covered.get(),
                    move || {
                        div()
                            .named("content-gate-cover")
                            .role(Role::Region)
                            .aria_label(move || Some(data.with(|p| p.reason.clone())))
                            .position(Position::Absolute)
                            .inset(0.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .padding(16.0)
                            .backdrop(Some(gui::Backdrop::new(18.0)))
                            .background(move || {
                                let t = c.get();
                                Some(t.card.opacity(if now.get() == ContentGateState::Hidden {
                                    0.82
                                } else {
                                    0.55
                                }))
                            })
                            .transition(Properties::BACKGROUND)
                            .duration_ms(motion::FAST * 1000.0)
                            .exit_animation(fade_out())
                            .child(dynamic_view(
                                move || now.get() == ContentGateState::Hidden,
                                move |&hidden| {
                                    let focus = FocusHandle::new();
                                    if chose.get_untracked() {
                                        after_layout(move || focus.focus());
                                    }
                                    if hidden {
                                        kept_hidden(c, data, sm, focus, choose).into_element()
                                    } else {
                                        choice(c, data, sm, focus, choose).into_element()
                                    }
                                },
                            ))
                    },
                ))
                .child(show(
                    move || !covered.get(),
                    move || {
                        let focus = FocusHandle::new();
                        if chose.get_untracked() {
                            after_layout(move || focus.focus());
                        }
                        row(8.0)
                            .named("content-gate-viewed")
                            .padding_left(14.0)
                            .padding_right(8.0)
                            .height(36.0)
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(glyph(Icon::Eye, 13.0))
                            .child(
                                text_bound(move || data.with(|p| p.reason.clone()))
                                    .flex_grow(1.0)
                                    .flex_basis(0.0)
                                    .truncate(true),
                            )
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::Xs)
                                    .track_focus(focus)
                                    .child(text_bound(move || data.with(|p| p.labels.hide_again.clone())))
                                    .into_div()
                                    .named("content-gate-hide")
                                    .on_click(move |_| choose(ContentGateState::Pending)),
                            )
                    },
                ))
        })
        .into_element()
    }
}

/// The cover's way out: a fade over the reveal's time.
fn fade_out() -> gui::Animation {
    gui::Animation::new(
        vec![gui::motion::Keyframe::new(
            1.0,
            gui::motion::Pose::default().opacity(Some(0.0)),
        )],
        REVEAL,
        motion::EASE_OUT,
    )
}

/// The reason, who covered it, and the two choices.
fn choice(
    c: ChatcnHandle,
    data: Computed<ContentGateProps>,
    sm: Computed<bool>,
    focus: FocusHandle,
    choose: impl Fn(ContentGateState) + Copy + 'static,
) -> gui::Div {
    col(6.0)
        .align_items(Align::Center)
        .text_align(TextAlign::Center)
        .child(
            div()
                .text_color(move || c.get().fg_muted)
                .child(glyph(Icon::EyeOff, 15.0)),
        )
        .child(
            text_bound(move || data.with(|p| p.reason.clone()))
                .named("content-gate-reason")
                .text_size(move || if sm.get() { 13.0 } else { 14.0 })
                .font_weight(600),
        )
        .child(show(
            move || data.with(|p| p.source.is_some()),
            move || {
                text_bound(move || data.with(|p| p.source.clone()).unwrap_or_default())
                    .named("content-gate-source")
                    .text_size(11.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(
            row(8.0)
                .margin_top(6.0)
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .child(text_bound(move || data.with(|p| p.labels.keep_hidden.clone())))
                        .into_div()
                        .named("content-gate-keep")
                        .on_click(move |_| choose(ContentGateState::Hidden)),
                )
                .child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .track_focus(focus)
                        .icon_start(glyph(Icon::Eye, 14.0))
                        .child(text_bound(move || data.with(|p| p.labels.view.clone())))
                        .into_div()
                        .named("content-gate-view")
                        .on_click(move |_| choose(ContentGateState::Shown)),
                ),
        )
}

/// Kept hidden: one line and Show anyway.
fn kept_hidden(
    c: ChatcnHandle,
    data: Computed<ContentGateProps>,
    sm: Computed<bool>,
    focus: FocusHandle,
    choose: impl Fn(ContentGateState) + Copy + 'static,
) -> gui::Div {
    col(8.0)
        .align_items(Align::Center)
        .text_align(TextAlign::Center)
        .child(
            div()
                .text_color(move || c.get().fg_muted)
                .child(glyph(Icon::EyeOff, 15.0)),
        )
        .child(
            text_bound(move || data.with(|p| format!("{}: {}", p.labels.hidden, lower_first(&p.reason))))
                .named("content-gate-hidden")
                .text_size(move || if sm.get() { 13.0 } else { 14.0 })
                .font_weight(600),
        )
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Xs)
                .track_focus(focus)
                .child(text_bound(move || data.with(|p| p.labels.show_anyway.clone())))
                .into_div()
                .named("content-gate-show")
                .text_color(move || c.get().fg_muted)
                .on_click(move |_| choose(ContentGateState::Shown)),
        )
}

/// `s` with its first letter in lower case, for after a colon (`Hidden: close up of a bear`).
fn lower_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}
