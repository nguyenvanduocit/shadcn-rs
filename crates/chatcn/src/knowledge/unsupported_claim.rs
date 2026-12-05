//! A claim no source backs: the text stays as written, a dotted amber rule flags it, and pressing it (or Enter)
//! opens a note saying why it needs checking, with an optional next step.
//!
//! Put it in a paragraph as an atomic inline (`text("…").child(unsupported_claim(…)).span("…")`): it wraps
//! with the words around it, and a long claim wraps inside its own box.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, HasPopup, Icon, Role, Signal, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::search_parts::{DottedRule, overlay};
use crate::motion;
use crate::theme::use_chatcn;

/// The claim, why it needs checking and the next step offered.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct UnsupportedClaimProps {
    /// The claim, as written.
    pub claim: String,
    /// Why it needs checking.
    pub note: String,
    /// The note's heading.
    pub title: String,
    /// The next step's label (`Search again`); shown when [`UnsupportedClaim::on_action`] is set.
    pub action: Option<String>,
}

impl Default for UnsupportedClaimProps {
    fn default() -> Self {
        Self {
            claim: String::new(),
            note: String::new(),
            title: "Check this".into(),
            action: None,
        }
    }
}

impl UnsupportedClaimProps {
    /// A claim and the reason it needs checking.
    #[must_use]
    pub fn new(claim: impl Into<String>, note: impl Into<String>) -> Self {
        Self {
            claim: claim.into(),
            note: note.into(),
            ..Self::default()
        }
    }
    setters!(claim: String, note: String, title: String, action: Option<String>);
}

/// A flagged claim; see [`unsupported_claim`].
#[must_use]
pub struct UnsupportedClaim {
    props: Value<UnsupportedClaimProps>,
    on_action: Option<Callback<()>>,
    default_open: bool,
}

/// Flag a claim no source backs, keeping its text.
pub fn unsupported_claim<M>(props: impl IntoValue<UnsupportedClaimProps, M>) -> UnsupportedClaim {
    UnsupportedClaim {
        props: props.into_value(),
        on_action: None,
        default_open: false,
    }
}

impl UnsupportedClaim {
    /// Run the next step (the note closes); the button shows when the props name an action.
    pub fn on_action(mut self, f: impl Fn() + 'static) -> Self {
        self.on_action = Some(Callback::new(move |()| f()));
        self
    }
    /// Open the note at mount.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }
}

impl IntoElement for UnsupportedClaim {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let c = use_chatcn();
            let open = Signal::new(self.default_open);
            let i = Interaction::new();
            let action = self.on_action;
            let has_handler = action.is_some();
            let trigger = div()
                .named("unsupported-claim")
                .interaction(i)
                .role(Role::Button)
                .focusable()
                .aria_has_popup(HasPopup::Dialog)
                .aria_expanded(move || Some(open.get()))
                .aria_label(move || data.with(|p| Some(format!("{}, {}: {}", p.claim, p.title.to_lowercase(), p.note))))
                .position(Position::Relative)
                .padding_bottom(3.0)
                .radius(2.0)
                .cursor(Cursor::Pointer)
                .background(move || (i.hovered() || open.get()).then(|| c.get().status.amber.bg))
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .child(text_bound(move || data.with(|p| p.claim.clone())).text_color(move || c.get().fg))
                .child(overlay(move || DottedRule {
                    color: c.get().status.amber.fg,
                }));
            crate::primitives::popover::popover(trigger, move |p| {
                p.padding(12.0).max_width(288.0).child(
                    div()
                        .named("unsupported-claim-note")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(6.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .icon_size(14.0)
                                .child(
                                    icon(Icon::TriangleAlert)
                                        .aria_hidden(true)
                                        .text_color(move || c.get().status.amber.fg),
                                )
                                .child(
                                    text_bound(move || data.with(|p| p.title.clone()))
                                        .font_weight(500)
                                        .text_size(14.0),
                                ),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.note.clone()))
                                .text_size(13.0)
                                .text_color(move || c.get().fg_muted),
                        )
                        .child(show(
                            move || has_handler && data.with(|p| p.action.is_some()),
                            move || {
                                let action = action.clone();
                                div().padding_top(4.0).child(
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .named("unsupported-claim-action")
                                        .icon_size(14.0)
                                        .child(icon(Icon::Search).aria_hidden(true))
                                        .child(text_bound(move || data.with(|p| p.action.clone().unwrap_or_default())))
                                        .on_click(move |_| {
                                            open.set(false);
                                            if let Some(action) = &action {
                                                let _called = action.call(());
                                            }
                                        }),
                                )
                            },
                        )),
                )
            })
            .open(open)
            .into_element()
        })
        .into_element()
    }
}
