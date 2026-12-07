//! Model-status.
use super::parts::{action, button_label, card, heading, quiet, row};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Div, Role, div};
/// How a model or service is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModelHealth {
    /// Working normally.
    #[default]
    Operational,
    /// Working, slower or with errors.
    Degraded,
    /// Down.
    Outage,
    /// Down for planned work.
    Maintenance,
}
/// Options and live data for model-status.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct ModelStatusProps {
    /// How the model is doing.
    pub status: ModelHealth,
    /// The model's name.
    pub model: String,
    /// The notice's heading, in place of the status's own.
    pub title: Option<String>,
    /// What is happening.
    pub message: Option<String>,
    /// When it was last updated, as written.
    pub time: Option<String>,
    /// The status page's address.
    pub status_url: Option<String>,
    /// A model the user can switch to meanwhile.
    pub fallback_model: Option<String>,
    /// Switch to the fallback model.
    pub on_switch_model: Option<gui::Callback<()>>,
    /// Dismiss the notice.
    pub on_dismiss: Option<gui::Callback<()>>,
    /// Open the status page; called with its address.
    pub on_open_link: Option<gui::Callback<String>>,
}

impl ModelStatusProps {
    setters!(status: ModelHealth, model: String, title: Option<String>, message: Option<String>, time: Option<String>, status_url: Option<String>, fallback_model: Option<String>);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_switch_model(mut self, f: impl Fn() + 'static) -> Self {
        self.on_switch_model = Some(gui::Callback::new(move |()| f()));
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
    pub fn on_open_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_link = Some(gui::Callback::new(f));
        self
    }
}
/// Build the model-status.
pub fn model_status<M>(props: impl IntoValue<ModelStatusProps, M>) -> Element {
    let props: Value<ModelStatusProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        card("model-status")
            .animation(crate::motion::fade_in(0.2))
            .role(move || {
                if data.with(|p| p.status) == ModelHealth::Outage {
                    Role::Alert
                } else {
                    Role::Status
                }
            })
            .child(
                row(8.0)
                    .child(model_status_dot(move || data.with(|p| p.status)))
                    .child(heading(move || {
                        data.with(|p| {
                            p.title.clone().unwrap_or_else(|| {
                                if p.model.is_empty() {
                                    p.status.label().to_owned()
                                } else {
                                    format!("{} · {}", p.model, p.status.label())
                                }
                            })
                        })
                    })),
            )
            .child(quiet(c, move || data.with(|p| p.message.clone().unwrap_or_default())))
            .child(quiet(c, move || data.with(|p| p.time.clone().unwrap_or_default())))
            .child(
                row(6.0)
                    .child(show(
                        move || data.with(|p| p.status_url.is_some() && p.on_open_link.is_some()),
                        move || {
                            action("model-status-link", "View status (opens in a new tab)", move || {
                                if let (Some(url), Some(f)) =
                                    latest.now(|p| (p.status_url.clone(), p.on_open_link.clone()))
                                {
                                    f.call(url);
                                }
                            })
                            .role(Role::Link)
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.fallback_model.is_some() && p.on_switch_model.is_some()),
                        move || {
                            button_label("model-status-switch", move || {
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
                        move || data.with(|p| p.on_dismiss.is_some()),
                        move || {
                            action("model-status-dismiss", "Dismiss", move || {
                                if let Some(f) = latest.now(|p| p.on_dismiss.clone()) {
                                    f.call(());
                                }
                            })
                        },
                    )),
            )
    })
    .into_element()
}

impl ModelHealth {
    /// The status, in words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Operational => "Operational",
            Self::Degraded => "Degraded",
            Self::Outage => "Outage",
            Self::Maintenance => "Maintenance",
        }
    }
}
/// Status dot. Pair with a text label.
pub fn model_status_dot<M>(state: impl IntoValue<ModelHealth, M>) -> Div {
    let c = crate::use_chatcn();
    let state = state.into_value();
    div().size(7.0).radius(4.0).aria_hidden(true).background(move || {
        let t = c.get();
        match crate::read(&state) {
            ModelHealth::Operational => t.status.green.fg,
            ModelHealth::Degraded => t.status.amber.fg,
            ModelHealth::Outage => t.status.red.fg,
            ModelHealth::Maintenance => t.status.blue.fg,
        }
    })
}
