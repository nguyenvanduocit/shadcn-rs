//! Rate-limit-banner.
use super::parts::{action, button_label, card, countdown, heading, quiet, remaining};
use crate::agents::parts::Latest;
use gui::Role;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use std::time::SystemTime;
/// How near the limit the user is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RateLimitState {
    /// Close to it.
    #[default]
    Approaching,
    /// At it: sending waits for the reset.
    Reached,
}
/// Where the banner sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RateLimitVariant {
    /// Docked over the composer.
    #[default]
    Docked,
    /// In the thread.
    Inline,
}
/// Options and live data for rate-limit-banner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RateLimitBannerProps {
    /// How near the limit the user is.
    pub state: RateLimitState,
    /// How many are left.
    pub remaining: u64,
    /// What is counted (`messages`).
    pub unit: String,
    /// When the limit resets.
    pub resets_at: Option<SystemTime>,
    /// The model whose limit this is.
    pub model: Option<String>,
    /// A model the user can switch to meanwhile.
    pub fallback_model: Option<String>,
    /// Where the banner sits.
    pub variant: RateLimitVariant,
    /// Switch to the fallback model.
    pub on_switch_model: Option<gui::Callback<()>>,
    /// The upgrade action.
    pub action: Option<gui::Callback<()>>,
    /// Dismiss the banner.
    pub on_dismiss: Option<gui::Callback<()>>,
    /// Called when the limit has reset.
    pub on_reset: Option<gui::Callback<()>>,
}
impl Default for RateLimitBannerProps {
    fn default() -> Self {
        Self {
            state: Default::default(),
            remaining: Default::default(),
            unit: "messages".into(),
            resets_at: Default::default(),
            model: Default::default(),
            fallback_model: Default::default(),
            variant: Default::default(),
            on_switch_model: Default::default(),
            action: Default::default(),
            on_dismiss: Default::default(),
            on_reset: Default::default(),
        }
    }
}
impl RateLimitBannerProps {
    setters!(state: RateLimitState, remaining: u64, unit: String, resets_at: Option<SystemTime>, model: Option<String>, fallback_model: Option<String>, variant: RateLimitVariant);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_switch_model(mut self, f: impl Fn() + 'static) -> Self {
        self.on_switch_model = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn action(mut self, f: impl Fn() + 'static) -> Self {
        self.action = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_reset(mut self, f: impl Fn() + 'static) -> Self {
        self.on_reset = Some(gui::Callback::new(move |()| f()));
        self
    }
}
/// Build the rate-limit-banner.
pub fn rate_limit_banner<M>(props: impl IntoValue<RateLimitBannerProps, M>) -> Element {
    let props: Value<RateLimitBannerProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let at = Computed::new(move || data.with(|p| p.resets_at));
        let left = remaining(at, move || {
            if let Some(f) = latest.now(|p| p.on_reset.clone()) {
                f.call(());
            }
        });
        card("rate-limit-banner")
            .animation(crate::motion::fade_in(0.2))
            .role(Role::Status)
            .padding(move || {
                if data.with(|p| p.variant) == RateLimitVariant::Docked {
                    10.0
                } else {
                    14.0
                }
            })
            .child(heading(move || {
                if left.get() == Some(0) {
                    return "Limit reset".to_owned();
                }
                data.with(|p| match p.state {
                    RateLimitState::Approaching => format!("{} {} remaining", p.remaining, p.unit),
                    RateLimitState::Reached => p
                        .model
                        .as_ref()
                        .map_or_else(|| "Rate limit reached".into(), |m| format!("{m} limit reached")),
                })
            }))
            .child(show(
                move || left.get().is_some_and(|s| s > 0),
                move || {
                    gui::div().aria_hidden(true).child(quiet(c, move || {
                        left.get()
                            .map_or_else(String::new, |s| format!("Resets in {}", countdown(s)))
                    }))
                },
            ))
            .child(show(
                move || data.with(|p| p.fallback_model.is_some() && p.on_switch_model.is_some()),
                move || {
                    button_label("rate-limit-banner-switch", move || {
                        data.with(|p| format!("Use {}", p.fallback_model.as_deref().unwrap_or_default()))
                    })
                    .on_click(move |_| {
                        if let Some(f) = latest.now(|p| p.on_switch_model.clone()) {
                            f.call(());
                        }
                    })
                },
            ))
            .child(show(
                move || data.with(|p| p.action.is_some()),
                move || {
                    action("rate-limit-banner-upgrade", "Upgrade", move || {
                        if let Some(f) = latest.now(|p| p.action.clone()) {
                            f.call(());
                        }
                    })
                },
            ))
            .child(show(
                move || data.with(|p| p.state == RateLimitState::Approaching && p.on_dismiss.is_some()),
                move || {
                    action("rate-limit-banner-dismiss", "Dismiss", move || {
                        if let Some(f) = latest.now(|p| p.on_dismiss.clone()) {
                            f.call(());
                        }
                    })
                },
            ))
    })
    .into_element()
}
