//! A compact hardware island with expandable agent and assistant states.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, NamedKey, Signal, clock};
use gui::{Computed, Element, Role, div, text, text_bound};
use std::time::Duration;
/// Agent activity shown in the island.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IslandStatus {
    /// At rest.
    #[default]
    Idle,
    /// Work in progress.
    Working,
    /// Waiting for an action.
    NeedsInput,
    /// Finished.
    Done,
    /// Failed.
    Error,
}
/// Explicit presentation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IslandForm {
    /// Choose from the live states.
    #[default]
    Auto,
    /// Hardware only.
    Rest,
    /// Inline status.
    Compact,
    /// Expanded card.
    Expanded,
    /// Assistant card.
    Assistant,
}
/// Assistant state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IslandAssistant {
    /// Assistant is absent.
    #[default]
    Off,
    /// Listening for input.
    Listening,
    /// Preparing an answer.
    Thinking,
    /// Showing an answer.
    Answering,
}
/// Aperture shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IslandPlatform {
    /// Wide hardware aperture.
    #[default]
    Pill,
    /// Compact round lens.
    Dot,
}
/// A card action.
#[derive(Clone, PartialEq)]
pub struct IslandAction {
    /// Visible button label.
    pub label: String,
    /// Host action.
    pub on_press: Callback<()>,
    /// Emphasize this choice.
    pub primary: bool,
}
/// Configuration for PhoneIsland.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PhoneIslandProps {
    /// The status.
    pub status: IslandStatus,
    /// The step.
    pub step: String,
    /// The title.
    pub title: String,
    /// The subtitle.
    pub subtitle: String,
    /// The icon.
    pub icon: Option<FrameSlot>,
    /// The progress.
    pub progress: Option<f32>,
    /// The actions.
    pub actions: Vec<IslandAction>,
    /// The form.
    pub form: IslandForm,
    /// The assistant.
    pub assistant: IslandAssistant,
    /// The core.
    pub core: Option<FrameSlot>,
    /// The children.
    pub children: Option<FrameSlot>,
    /// The on expanded change.
    pub on_expanded_change: Option<Callback<bool>>,
    /// The platform.
    pub platform: IslandPlatform,
    /// The reduced motion.
    pub reduced_motion: Option<bool>,
}
impl Default for PhoneIslandProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            step: Default::default(),
            title: Default::default(),
            subtitle: Default::default(),
            icon: Default::default(),
            progress: Default::default(),
            actions: Default::default(),
            form: Default::default(),
            assistant: Default::default(),
            core: Default::default(),
            children: Default::default(),
            on_expanded_change: Default::default(),
            platform: Default::default(),
            reduced_motion: Default::default(),
        }
    }
}
impl PhoneIslandProps {
    setters!(status: IslandStatus, step: String, title: String, subtitle: String, icon: Option<FrameSlot>, progress: Option<f32>, actions: Vec<IslandAction>, form: IslandForm, assistant: IslandAssistant, core: Option<FrameSlot>, children: Option<FrameSlot>, on_expanded_change: Option<Callback<bool>>, platform: IslandPlatform, reduced_motion: Option<bool>);
}

/// Show hardware status and task controls without duplicating announcements.
pub fn phone_island<M>(props: impl IntoValue<PhoneIslandProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let opened = Signal::new(None::<bool>);
        let focus = gui::FocusHandle::new();
        let first = gui::FocusHandle::new();
        let card = gui::FocusHandle::new();
        let owner = gui::Owner::current();
        let has_action = move || {
            data.with(|p| !p.actions.is_empty() && matches!(p.status, IslandStatus::NeedsInput | IslandStatus::Error))
        };
        let form = move || {
            data.with(|p| {
                if p.form != IslandForm::Auto {
                    p.form
                } else if p.assistant != IslandAssistant::Off {
                    IslandForm::Assistant
                } else if opened
                    .get()
                    .unwrap_or(matches!(p.status, IslandStatus::NeedsInput | IslandStatus::Error))
                {
                    IslandForm::Expanded
                } else if p.status != IslandStatus::Idle {
                    IslandForm::Compact
                } else {
                    IslandForm::Rest
                }
            })
        };
        let small = move || matches!(form(), IslandForm::Rest | IslandForm::Compact);
        let set = move |yes| {
            opened.set(Some(yes));
            if let Some(cb) = latest.now(|p| p.on_expanded_change.clone()) {
                cb.call(yes);
            }
            if let Some(owner) = owner {
                owner.after_layout(move || {
                    if yes {
                        if has_action() {
                            first.focus();
                        } else {
                            card.focus();
                        }
                    } else {
                        focus.focus();
                    }
                });
            }
        };
        let speech = Signal::new(None::<String>);
        let last = Signal::new(None::<Duration>);
        let _status = gui::watch(
            move || data.with(|p| (p.status, p.title.clone(), p.assistant)),
            move |(_, title, _), _| {
                opened.set(None);
                last.set(None);
                speech.set((!title.is_empty()).then(|| title.clone()));
            },
        );
        let _step = gui::watch(
            move || data.with(|p| p.step.clone()),
            move |step, _| {
                let now = clock::current_time();
                if !step.is_empty()
                    && last
                        .get_untracked()
                        .is_none_or(|t| now.saturating_sub(t) >= Duration::from_secs(3))
                {
                    last.set(Some(now));
                    speech.set(Some(step.clone()));
                }
            },
        );
        let pressed = crate::evals::scores_parts::OnePress::new(move || {
            data.with(|p| {
                (
                    p.status,
                    p.title.clone(),
                    p.actions
                        .iter()
                        .map(|a| (&a.label, a.primary))
                        .map(|(label, primary)| (label.clone(), primary))
                        .collect::<Vec<_>>(),
                )
            })
        });
        let motion = move || !data.with(|p| p.reduced_motion).unwrap_or_else(crate::motion::reduced);
        col(5.0)
            .named("phone-island")
            .align_items(Align::Center)
            .position(Position::Relative)
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Escape) && !small() && !has_action() {
                    set(false);
                    true
                } else {
                    false
                }
            })
            .child(crate::agents::parts::announcer("phone-island-status", move || {
                speech.get()
            }))
            .child(show(small, move || {
                let working = move || form() == IslandForm::Compact;
                row(6.0)
                    .named("phone-island-compact")
                    .position(Position::Relative)
                    .height(move || if working() { 36.0 } else { 28.0 })
                    .min_width(move || {
                        if data.with(|p| p.platform == IslandPlatform::Dot) {
                            28.0
                        } else {
                            104.0
                        }
                    })
                    .padding_x(8.0)
                    .radius(20.0)
                    .background(gui::Color::BLACK)
                    .text_color(gui::Color::WHITE)
                    .child(show(working, move || {
                        row(6.0)
                            .named("phone-island-open")
                            .role(Role::Button)
                            .track_focus(focus)
                            .focusable()
                            .hit_slop(Edges::all(8.0))
                            .aria_expanded(Some(false))
                            .aria_label("Show agent activity")
                            .on_click(move |_| set(true))
                            .child(text_bound(move || data.with(|p| p.title.clone())).truncate(true))
                            .child(muted(move || data.with(|p| p.step.clone())).text_color(gui::Color::WHITE))
                    }))
            }))
            .child(show(
                move || !small(),
                move || {
                    col(7.0)
                        .named("phone-island-card")
                        .track_focus(card)
                        .tab_stop(false)
                        .position(Position::Relative)
                        .width(330.0)
                        .padding(10.0)
                        .radius(22.0)
                        .background(gui::Color::BLACK)
                        .text_color(gui::Color::WHITE)
                        .animation(crate::motion::fade_in(if motion() { 0.18 } else { 0.12 }))
                        .child(
                            row(8.0)
                                .child(slot(move || data.with(|p| p.icon.clone())))
                                .child(show(
                                    move || data.with(|p| p.icon.is_none() && p.status == IslandStatus::Working),
                                    || shadcn::spinner().size(18.0),
                                ))
                                .child(
                                    col(3.0)
                                        .child(text_bound(move || data.with(|p| p.title.clone())).font_weight(650))
                                        .child(text_bound(move || data.with(|p| p.subtitle.clone())).text_size(12.0)),
                                ),
                        )
                        .child(show(
                            move || data.with(|p| p.status == IslandStatus::Working && p.progress.is_some()),
                            move || {
                                div()
                                    .height(4.0)
                                    .radius(3.0)
                                    .background(move || c.get().border_strong)
                                    .role(Role::ProgressIndicator)
                                    .aria_label("Agent progress")
                                    .aria_value_range(move || {
                                        gui::ValueRange::default()
                                            .min(0.0)
                                            .max(1.0)
                                            .now(data.with(|p| p.progress.map(|v| f64::from(unit(v)))))
                                    })
                                    .child(
                                        div()
                                            .height(4.0)
                                            .radius(3.0)
                                            .width(move || {
                                                Length::Fraction(data.with(|p| unit(p.progress.unwrap_or(0.0))))
                                            })
                                            .background(move || c.get().accent),
                                    )
                            },
                        ))
                        .child(show(
                            move || form() == IslandForm::Assistant,
                            move || {
                                row(8.0)
                                    .child(slot(move || data.with(|p| p.core.clone())))
                                    .child(show(
                                        move || data.with(|p| p.core.is_none()),
                                        move || {
                                            crate::voice::voice_orb(crate::voice::VoiceOrbProps::default().state(
                                                move || {
                                                    data.with(|p| match p.assistant {
                                                        IslandAssistant::Off => crate::voice::VoiceOrbState::Idle,
                                                        IslandAssistant::Listening => {
                                                            crate::voice::VoiceOrbState::Listening
                                                        }
                                                        IslandAssistant::Thinking => {
                                                            crate::voice::VoiceOrbState::Thinking
                                                        }
                                                        IslandAssistant::Answering => {
                                                            crate::voice::VoiceOrbState::Speaking
                                                        }
                                                    })
                                                },
                                            ))
                                        },
                                    ))
                                    .child(slot(move || data.with(|p| p.children.clone())))
                            },
                        ))
                        .child(show(has_action, move || {
                            dynamic_view(
                                move || {
                                    data.with(|p| {
                                        p.actions
                                            .iter()
                                            .take(2)
                                            .map(|a| (a.label.clone(), a.primary))
                                            .collect::<Vec<_>>()
                                    })
                                },
                                move |actions| {
                                    row(5.0).children(actions.iter().cloned().enumerate().map(
                                        |(i, (label, primary))| {
                                            shadcn::button(
                                                if primary {
                                                    shadcn::ButtonVariant::Default
                                                } else {
                                                    shadcn::ButtonVariant::Outline
                                                },
                                                shadcn::ButtonSize::Sm,
                                            )
                                            .height(44.0)
                                            .named("phone-island-action")
                                            .when(i == 0, |d| d.track_focus(first))
                                            .disabled(move || pressed.held())
                                            .on_click(move |_| {
                                                if let Some(action) = latest.now(|p| p.actions.get(i).cloned())
                                                    && pressed.take()
                                                {
                                                    action.on_press.call(());
                                                }
                                            })
                                            .child(text(label))
                                        },
                                    ))
                                },
                            )
                        }))
                        .child(show(
                            move || !has_action(),
                            move || button("phone-island-close", || "Close".into(), || false, move || set(false)),
                        ))
                },
            ))
    })
    .into_element()
}
