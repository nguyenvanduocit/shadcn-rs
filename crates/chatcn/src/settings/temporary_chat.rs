//! Temporary-chat.
use super::parts::{action, button_label, card, heading, quiet};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Role, Signal, Toggled};
/// How the toggle shows itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TemporaryChatToggleVariant {
    /// An icon button.
    #[default]
    Icon,
    /// A button with its label.
    Label,
}
/// How the banner shows itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TemporaryChatBannerVariant {
    /// A card in the empty chat.
    #[default]
    Card,
    /// A thin bar over the thread.
    Bar,
}
/// The banner a temporary chat shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TemporaryChatBannerProps {
    /// How it shows itself.
    pub variant: TemporaryChatBannerVariant,
    /// Its heading.
    pub title: String,
    /// What a temporary chat means.
    pub description: String,
    /// Turn temporary chat off.
    pub on_turn_off: Option<gui::Callback<()>>,
}
impl Default for TemporaryChatBannerProps {
    fn default() -> Self {
        Self {
            variant: Default::default(),
            title: "Temporary chat".into(),
            description: "This chat stays out of history and memory.".into(),
            on_turn_off: Default::default(),
        }
    }
}
impl TemporaryChatBannerProps {
    setters!(variant: TemporaryChatBannerVariant, title: String, description: String);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_turn_off(mut self, f: impl Fn() + 'static) -> Self {
        self.on_turn_off = Some(gui::Callback::new(move |()| f()));
        self
    }
}
/// Options and live data for temporary-chat.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct TemporaryChatProps {
    /// Whether temporary chat is on, when the app owns it.
    pub pressed: Option<bool>,
    /// Whether it starts on, when the toggle owns it.
    pub default_pressed: bool,
    /// How the toggle shows itself.
    pub variant: TemporaryChatToggleVariant,
    /// The keyboard shortcut it names.
    pub shortcut: Option<String>,
    /// Whether the toggle takes no input.
    pub disabled: bool,
    /// Called with the new state.
    pub on_pressed_change: Option<gui::Callback<bool>>,
}

impl TemporaryChatProps {
    setters!(pressed: Option<bool>, default_pressed: bool, variant: TemporaryChatToggleVariant, shortcut: Option<String>, disabled: bool);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_pressed_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_pressed_change = Some(gui::Callback::new(f));
        self
    }
}
/// Build the temporary-chat.
pub fn temporary_chat<M>(props: impl IntoValue<TemporaryChatProps, M>) -> Element {
    let props: Value<TemporaryChatProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let local = Signal::new(data.with_untracked(|p| p.default_pressed));
        let pressed = move || data.with(|p| p.pressed).unwrap_or_else(|| local.get());
        button_label("temporary-chat-toggle", move || {
            data.with(|p| match p.variant {
                TemporaryChatToggleVariant::Icon => "◷".to_owned(),
                TemporaryChatToggleVariant::Label => "Temporary chat".to_owned(),
            })
        })
        .aria_label("Temporary chat")
        .aria_pressed(move || Some(if pressed() { Toggled::True } else { Toggled::False }))
        .disabled(move || data.with(|p| p.disabled))
        .on_click(move |_| {
            let (controlled, disabled, change) = latest.now(|p| (p.pressed, p.disabled, p.on_pressed_change.clone()));
            if disabled {
                return;
            }
            let next = !controlled.unwrap_or_else(|| local.get_untracked());
            if controlled.is_none() {
                local.set(next);
            }
            if let Some(f) = change {
                f.call(next);
            }
        })
    })
    .into_element()
}

/// The banner of a temporary chat: what it means and a way to turn it off.
pub fn temporary_chat_banner<M>(props: impl IntoValue<TemporaryChatBannerProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = crate::use_chatcn();
        card("temporary-chat-banner")
            .role(Role::Status)
            .animation(crate::motion::fade_in(0.2))
            .padding(move || {
                if data.with(|p| p.variant) == TemporaryChatBannerVariant::Bar {
                    8.0
                } else {
                    16.0
                }
            })
            .child(heading(move || data.with(|p| p.title.clone())))
            .child(quiet(c, move || data.with(|p| p.description.clone())))
            .child(show(
                move || data.with(|p| p.on_turn_off.is_some()),
                move || {
                    action("temporary-chat-off", "Turn off", move || {
                        if let Some(f) = latest.now(|p| p.on_turn_off.clone()) {
                            f.call(());
                        }
                    })
                },
            ))
    })
    .into_element()
}
