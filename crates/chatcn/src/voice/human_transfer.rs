//! A handoff panel retaining the context passed to a human agent.
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, each};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, div, text, text_bound};
use gui::{Live, Role};
use shadcn::{ButtonSize, ButtonVariant, button};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HumanTransferStatus {
    /// Queued.
    #[default]
    Queued,
    /// Ringing.
    Ringing,
    /// Connected.
    Connected,
    /// Unavailable.
    Unavailable,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct HumanTransferProps {
    /// Status.
    pub status: Value<HumanTransferStatus>,
    /// Team.
    pub team: Value<String>,
    /// Agent name.
    pub agent_name: Value<String>,
    /// Position.
    pub position: Value<Option<u32>>,
    /// Wait s.
    pub wait_s: Value<Option<u32>>,
    /// Reason.
    pub reason: Value<String>,
    /// Summary.
    pub summary: Value<Vec<String>>,
    /// On cancel.
    pub on_cancel: Option<Callback<()>>,
    /// On callback.
    pub on_callback: Option<Callback<()>>,
}

impl Default for HumanTransferProps {
    fn default() -> Self {
        Self {
            status: Value::Fixed(HumanTransferStatus::Queued),
            team: Value::Fixed("Support".to_owned()),
            agent_name: Value::Fixed("".to_owned()),
            position: Value::Fixed(None),
            wait_s: Value::Fixed(None),
            reason: Value::Fixed("".to_owned()),
            summary: Value::Fixed(Vec::new()),
            on_cancel: None,
            on_callback: None,
        }
    }
}

impl HumanTransferProps {
    /// Bind status to a value or getter.
    pub fn status<M>(mut self, value: impl IntoValue<HumanTransferStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Bind team to a value or getter.
    pub fn team<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.team = value.into_value();
        self
    }

    /// Bind agent name to a value or getter.
    pub fn agent_name<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.agent_name = value.into_value();
        self
    }

    /// Bind position to a value or getter.
    pub fn position<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.position = value.into_value();
        self
    }

    /// Bind wait s to a value or getter.
    pub fn wait_s<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.wait_s = value.into_value();
        self
    }

    /// Bind reason to a value or getter.
    pub fn reason<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.reason = value.into_value();
        self
    }

    /// Bind summary to a value or getter.
    pub fn summary<M>(mut self, value: impl IntoValue<Vec<String>, M>) -> Self {
        self.summary = value.into_value();
        self
    }

    /// Register the cancel handler.
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the callback handler.
    pub fn on_callback(mut self, f: impl Fn() + 'static) -> Self {
        self.on_callback = Some(Callback::from(move |()| f()));
        self
    }
}

/// Report transfer progress and offer the matching recovery action.
pub fn human_transfer(p: HumanTransferProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let (status, label, wait, reason, summary, actions) = (
            p.status.clone(),
            p.clone(),
            p.clone(),
            p.reason.clone(),
            p.summary.clone(),
            p,
        );
        div()
            .named("human-transfer")
            .role(Role::Group)
            .padding(16.0)
            .radius(move || c.get().radius.lg)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .background(move || Some(c.get().surface))
            .child(
                div().aria_live(Live::Polite).child(
                    text_bound(move || match read(&label.status) {
                        HumanTransferStatus::Queued => format!("Waiting for {}", read(&label.team)),
                        HumanTransferStatus::Ringing => format!("Calling {}", read(&label.team)),
                        HumanTransferStatus::Connected => format!("Connected to {}", read(&label.agent_name)),
                        HumanTransferStatus::Unavailable => format!("{} is unavailable", read(&label.team)),
                    })
                    .font_weight(600),
                ),
            )
            .child(
                text_bound(move || {
                    if read(&wait.status) != HumanTransferStatus::Queued {
                        return String::new();
                    }
                    let place = read(&wait.position).map(|n| format!("Position {n}"));
                    let time = read(&wait.wait_s).map(|n| format!("Estimated wait: {n} s"));
                    place.into_iter().chain(time).collect::<Vec<_>>().join(" · ")
                })
                .text_color(move || c.get().fg_muted),
            )
            .child(text_bound(move || read(&reason)))
            .child(div().child(each(
                move || read(&summary).into_iter().enumerate().collect(),
                |r| r.0,
                move |r| text_bound(move || r.item().1),
            )))
            .child(dynamic_view(
                move || read(&status),
                move |s| {
                    let action = match s {
                        HumanTransferStatus::Queued | HumanTransferStatus::Ringing => {
                            actions.on_cancel.clone().map(|f| ("Cancel transfer", f))
                        }
                        HumanTransferStatus::Unavailable => {
                            actions.on_callback.clone().map(|f| ("Request callback", f))
                        }
                        HumanTransferStatus::Connected => None,
                    };
                    div().when_some(action, |d, (caption, f)| {
                        d.child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("human-transfer-action")
                                .child(text(caption))
                                .on_click(move |_| {
                                    f.call(());
                                }),
                        )
                    })
                },
            ))
    })
    .into_element()
}
