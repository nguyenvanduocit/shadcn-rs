//! Plug connect interaction.

use super::run_check::{button, column, note, pointer_motion, row};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, div, text_bound};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// Connection state supplied by the host.
pub enum PlugConnectStatus {
    /// Disconnected.
    #[default]
    Idle,
    /// Waiting for the handshake.
    Connecting,
    /// The server answered.
    Connected,
    /// The handshake was refused.
    Error,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PlugConnectProps {
    /// status setting.
    pub status: PlugConnectStatus,
    /// from setting.
    pub from: String,
    /// to setting.
    pub to: String,
    /// detail setting.
    pub detail: String,
    /// on connect setting.
    pub on_connect: Option<gui::Callback<()>>,
}
impl Default for PlugConnectProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            from: "App".into(),
            to: "Server".into(),
            detail: "".into(),
            on_connect: None,
        }
    }
}
impl PlugConnectProps {
    setters!(status: PlugConnectStatus, from: String, to: String, detail: String);
    /// Install the on connect callback.
    #[must_use]
    pub fn on_connect(mut self, f: impl Fn() + 'static) -> Self {
        self.on_connect = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the plug connect.
pub fn plug_connect<M>(props: impl IntoValue<PlugConnectProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let state = move || p.with(|x| x.status);
        let c = crate::use_chatcn();
        let available = move || matches!(state(), PlugConnectStatus::Idle | PlugConnectStatus::Error);
        let guard = crate::evals::scores_parts::OnePress::new(state);
        let pending = move || state() == PlugConnectStatus::Connecting;
        let tick = crate::agents::parts::use_now(Duration::from_millis(32), move || {
            pending() && !crate::motion::reduced()
        });
        let (pulse, pulse_tick) = super::run_check::phase(state, Duration::from_millis(640), |_, n| {
            *n == PlugConnectStatus::Connected
        });
        let cable = crate::data::parts::canvas(move || {
            let t = c.get();
            let line = if state() == PlugConnectStatus::Connected {
                t.status.green.fg
            } else {
                t.border
            };
            let mut draw = vec![gui::Path::rect(0.0, 13.0, 112.0, 2.0).fill(line)];
            if pending() && !crate::motion::reduced() {
                let offset = crate::generative_ui::parts::fcount(
                    usize::try_from(tick.get().as_millis() / 16 % 14).unwrap_or_default(),
                );
                for pos in [0.0_f32, 18.0, 36.0, 54.0, 72.0, 90.0] {
                    draw.push(gui::Path::rect(pos + offset, 13.0, 5.0, 2.0).fill(t.accent));
                }
            }
            if let Some(start) = pulse.get().filter(|_| !crate::motion::reduced()) {
                let x = (pulse_tick.get().saturating_sub(start).as_secs_f32() / 0.64).clamp(0.0, 1.0) * 110.0;
                draw.push(gui::Path::circle(x, 14.0, 3.0).fill(t.status.green.fg));
            }
            draw
        });
        column()
            .named("plug-connect")
            .gap(10.0)
            .child(
                row()
                    .child(text_bound(move || p.with(|x| x.from.clone())).font_weight(600))
                    .child(
                        div()
                            .width(112.0)
                            .height(28.0)
                            .position(Position::Relative)
                            .aria_hidden(true)
                            .child(cable.width(112.0).height(28.0))
                            .child(
                                div()
                                    .position(Position::Absolute)
                                    .left(5.0)
                                    .top(5.0)
                                    .translate_x(move || gui::style::Calc::px(if available() { 72.0 } else { 8.0 }))
                                    .transition(move || {
                                        if pointer_motion() {
                                            Properties::TRANSFORM
                                        } else {
                                            Properties::NONE
                                        }
                                    })
                                    .duration_ms(move || {
                                        if state() == PlugConnectStatus::Error {
                                            560.0
                                        } else {
                                            480.0
                                        }
                                    })
                                    .ease(crate::motion::EASE_OUT)
                                    .child(super::run_check::icon_mark(Icon::Link2, 18.0)),
                            ),
                    )
                    .child(text_bound(move || p.with(|x| x.to.clone())).font_weight(600)),
            )
            .child(
                row()
                    .child(
                        note(move || {
                            p.with(|x| {
                                let title = match x.status {
                                    PlugConnectStatus::Idle => "Not connected",
                                    PlugConnectStatus::Connecting => "Connecting",
                                    PlugConnectStatus::Connected => "Connected",
                                    PlugConnectStatus::Error => "Connection refused",
                                };
                                if x.detail.is_empty() {
                                    title.into()
                                } else {
                                    format!("{title} · {}", x.detail)
                                }
                            })
                        })
                        .named("plug-connect-status")
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite),
                    )
                    .child(show(
                        move || available() && p.with(|x| x.on_connect.is_some()),
                        move || {
                            button(
                                "plug-connect-action",
                                move || {
                                    if state() == PlugConnectStatus::Error {
                                        "Try again".into()
                                    } else {
                                        "Connect".into()
                                    }
                                },
                                move || {
                                    if let Some(f) = source.now(|x| {
                                        matches!(x.status, PlugConnectStatus::Idle | PlugConnectStatus::Error)
                                            .then(|| x.on_connect.clone())
                                            .flatten()
                                    }) {
                                        guard.run(|| {
                                            let _ = f.call(());
                                        });
                                    }
                                },
                            )
                        },
                    )),
            )
            .into_element()
    })
    .into_element()
}
