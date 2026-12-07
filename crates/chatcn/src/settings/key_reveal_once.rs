//! Key-reveal-once.
use super::parts::{button_label, card, col, heading, quiet, row};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Live, Role, Signal, Toggled};
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct KeyRevealOnceLabels {
    /// The heading.
    pub title: String,
    /// The line saying the key is shown once.
    pub description: String,
    /// Hide the secret.
    pub hide: String,
    /// Show the secret.
    pub show: String,
    /// Copy the secret.
    pub copy: String,
    /// Copy the secret as an environment line.
    pub copy_env: String,
    /// Said once copied.
    pub copied: String,
    /// Close.
    pub done: String,
    /// Asked when closing before copying.
    pub confirm: String,
    /// Stay and copy.
    pub go_back: String,
    /// Close without copying.
    pub discard: String,
}
impl Default for KeyRevealOnceLabels {
    fn default() -> Self {
        Self {
            title: "Save your new key".into(),
            description: "Copy the key now. It will only be shown once.".into(),
            hide: "Hide".into(),
            show: "Show".into(),
            copy: "Copy key".into(),
            copy_env: "Copy .env line".into(),
            copied: "Copied".into(),
            done: "Done".into(),
            confirm: "Close without copying the key?".into(),
            go_back: "Go back".into(),
            discard: "Close anyway".into(),
        }
    }
}
impl KeyRevealOnceLabels {
    setters!(title: String, description: String, hide: String, show: String, copy: String, copy_env: String, copied: String, done: String, confirm: String, go_back: String, discard: String);
}
/// Options and live data for key-reveal-once.
#[derive(Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct KeyRevealOnceProps {
    /// The secret, shown once.
    pub secret: String,
    /// The key's name.
    pub name: String,
    /// The environment variable the secret goes in.
    pub env_name: Option<String>,
    /// Its words.
    pub labels: KeyRevealOnceLabels,
    /// Called when the user closes it.
    pub on_done: Option<gui::Callback<()>>,
}

impl std::fmt::Debug for KeyRevealOnceProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyRevealOnceProps")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl KeyRevealOnceProps {
    setters!(secret: String, name: String, env_name: Option<String>, labels: KeyRevealOnceLabels);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_done(mut self, f: impl Fn() + 'static) -> Self {
        self.on_done = Some(gui::Callback::new(move |()| f()));
        self
    }
}
/// Build the key-reveal-once.
pub fn key_reveal_once<M>(props: impl IntoValue<KeyRevealOnceProps, M>) -> Element {
    let props: Value<KeyRevealOnceProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let copied = crate::hooks::use_copy();
        let env_copied = crate::hooks::use_copy();
        let confirmed = Signal::new(false);
        let done = Signal::new(false);
        let hidden = Signal::new(false);
        let confirm = Signal::new(false);
        let _copied = gui::watch(
            move || copied.copied() || env_copied.copied(),
            move |&yes, _| {
                if yes {
                    confirmed.set(true);
                }
            },
        );
        let finish = move || {
            if !done.get_untracked() {
                done.set(true);
                if let Some(f) = latest.now(|p| p.on_done.clone()) {
                    f.call(());
                }
            }
        };
        show(
            move || !done.get(),
            move || {
                card("key-reveal-once")
                    .child(heading(move || data.with(|p| p.labels.title.clone())))
                    .child(quiet(c, move || data.with(|p| p.name.clone())))
                    .child(quiet(c, move || data.with(|p| p.labels.description.clone())))
                    .child(quiet(c, move || {
                        if hidden.get() {
                            "••••••••••••".into()
                        } else {
                            data.with(|p| p.secret.clone())
                        }
                    }))
                    .child(
                        row(6.0)
                            .child(
                                button_label("key-reveal-once-hide", move || {
                                    data.with(|p| {
                                        if hidden.get() {
                                            p.labels.show.clone()
                                        } else {
                                            p.labels.hide.clone()
                                        }
                                    })
                                })
                                .aria_pressed(move || Some(if hidden.get() { Toggled::True } else { Toggled::False }))
                                .on_click(move |_| hidden.set(!hidden.get_untracked())),
                            )
                            .child(
                                button_label("key-reveal-once-copy", move || {
                                    data.with(|p| {
                                        if copied.copied() {
                                            p.labels.copied.clone()
                                        } else {
                                            p.labels.copy.clone()
                                        }
                                    })
                                })
                                .aria_live(Live::Polite)
                                .disabled(move || hidden.get())
                                .on_click(move |_| {
                                    if !hidden.get_untracked() {
                                        copied.copy(latest.now(|p| p.secret.clone()));
                                    }
                                }),
                            )
                            .child(show(
                                move || data.with(|p| p.env_name.is_some()),
                                move || {
                                    button_label("key-reveal-once-env", move || {
                                        data.with(|p| {
                                            if env_copied.copied() {
                                                p.labels.copied.clone()
                                            } else {
                                                p.labels.copy_env.clone()
                                            }
                                        })
                                    })
                                    .aria_live(Live::Polite)
                                    .disabled(move || hidden.get())
                                    .on_click(move |_| {
                                        if !hidden.get_untracked()
                                            && let Some(line) =
                                                latest.now(|p| p.env_name.as_ref().map(|n| format!("{n}={}", p.secret)))
                                        {
                                            env_copied.copy(line);
                                        }
                                    })
                                },
                            )),
                    )
                    .child(show(
                        move || !confirm.get(),
                        move || {
                            button_label("key-reveal-once-done", move || data.with(|p| p.labels.done.clone())).on_click(
                                move |_| {
                                    if confirmed.get_untracked() {
                                        finish();
                                    } else {
                                        confirm.set(true);
                                    }
                                },
                            )
                        },
                    ))
                    .child(show(
                        move || confirm.get(),
                        move || {
                            col(6.0)
                                .role(Role::Alert)
                                .child(quiet(c, move || data.with(|p| p.labels.confirm.clone())))
                                .child(
                                    button_label("key-reveal-once-back", move || {
                                        data.with(|p| p.labels.go_back.clone())
                                    })
                                    .on_click(move |_| confirm.set(false)),
                                )
                                .child(
                                    button_label("key-reveal-once-discard", move || {
                                        data.with(|p| p.labels.discard.clone())
                                    })
                                    .on_click(move |_| finish()),
                                )
                        },
                    ))
            },
        )
    })
    .into_element()
}
