//! Compact voice session status and controls.
use super::{
    voice_controls::toggle,
    voice_orb::{VoiceOrbProps, VoiceOrbSize, VoiceOrbState, voice_orb},
    waveform::{WaveformProps, waveform},
};
use crate::{read, use_chatcn};
use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Element, div, text, text_bound};
use gui::{Live, NamedKey, Role, Signal, clock};
use shadcn::{ButtonSize, ButtonVariant, button};
use std::time::Duration;
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PresenceForm {
    /// Auto.
    #[default]
    Auto,
    /// Dot.
    Dot,
    /// Pill.
    Pill,
    /// Card.
    Card,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PresenceAnchor {
    /// Bottom.
    #[default]
    Bottom,
    /// Top.
    Top,
    /// Center.
    Center,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PresenceToolState {
    /// Running.
    #[default]
    Running,
    /// Done.
    Done,
    /// Error.
    Error,
}

/// One caption in the compact summary.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresenceLine {
    /// Speaker name.
    pub role: String,
    /// Caption text.
    pub text: String,
    /// True once stable.
    pub final_text: bool,
}
/// One tool chip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresenceTool {
    /// Tool run id.
    pub id: String,
    /// Tool's display name.
    pub label: String,
    /// Run state.
    pub state: PresenceToolState,
}
/// A voice core renderer supplied by the application.
pub type PresenceCore = std::rc::Rc<dyn Fn(VoiceOrbProps) -> Element>;
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct PresencePillProps {
    /// State.
    pub state: Value<VoiceOrbState>,
    /// Level.
    pub level: Value<Option<f32>>,
    /// Input level.
    pub input_level: Value<Option<f32>>,
    /// Output level.
    pub output_level: Value<Option<f32>>,
    /// Simulate.
    pub simulate: Value<bool>,
    /// Form.
    pub form: Value<PresenceForm>,
    /// Anchor.
    pub anchor: Value<PresenceAnchor>,
    /// Core.
    pub core: Option<PresenceCore>,
    /// Transcript.
    pub transcript: Value<Vec<PresenceLine>>,
    /// Tools.
    pub tools: Value<Vec<PresenceTool>>,
    /// Muted.
    pub muted: Bind<bool>,
    /// On start.
    pub on_start: Option<Callback<()>>,
    /// On end.
    pub on_end: Option<Callback<()>>,
    /// Labels.
    pub labels: std::collections::BTreeMap<String, String>,
    /// Reduced motion.
    pub reduced_motion: Value<Option<bool>>,
}

impl Default for PresencePillProps {
    fn default() -> Self {
        Self {
            state: Value::Fixed(VoiceOrbState::Idle),
            level: Value::Fixed(None),
            input_level: Value::Fixed(None),
            output_level: Value::Fixed(None),
            simulate: Value::Fixed(false),
            form: Value::Fixed(PresenceForm::Auto),
            anchor: Value::Fixed(PresenceAnchor::Bottom),
            core: None,
            transcript: Value::Fixed(Vec::new()),
            tools: Value::Fixed(Vec::new()),
            muted: Bind::default(),
            on_start: None,
            on_end: None,
            labels: Default::default(),
            reduced_motion: Value::Fixed(None),
        }
    }
}

impl PresencePillProps {
    setters!(core: Option<PresenceCore>, muted: Bind<bool>, labels: std::collections::BTreeMap<String,String>);
    /// Bind state to a value or getter.
    pub fn state<M>(mut self, value: impl IntoValue<VoiceOrbState, M>) -> Self {
        self.state = value.into_value();
        self
    }

    /// Bind level to a value or getter.
    pub fn level<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.level = value.into_value();
        self
    }

    /// Bind input level to a value or getter.
    pub fn input_level<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.input_level = value.into_value();
        self
    }

    /// Bind output level to a value or getter.
    pub fn output_level<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.output_level = value.into_value();
        self
    }

    /// Bind simulate to a value or getter.
    pub fn simulate<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.simulate = value.into_value();
        self
    }

    /// Bind form to a value or getter.
    pub fn form<M>(mut self, value: impl IntoValue<PresenceForm, M>) -> Self {
        self.form = value.into_value();
        self
    }

    /// Bind anchor to a value or getter.
    pub fn anchor<M>(mut self, value: impl IntoValue<PresenceAnchor, M>) -> Self {
        self.anchor = value.into_value();
        self
    }

    /// Bind transcript to a value or getter.
    pub fn transcript<M>(mut self, value: impl IntoValue<Vec<PresenceLine>, M>) -> Self {
        self.transcript = value.into_value();
        self
    }

    /// Bind tools to a value or getter.
    pub fn tools<M>(mut self, value: impl IntoValue<Vec<PresenceTool>, M>) -> Self {
        self.tools = value.into_value();
        self
    }

    /// Register the start handler.
    pub fn on_start(mut self, f: impl Fn() + 'static) -> Self {
        self.on_start = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the end handler.
    pub fn on_end(mut self, f: impl Fn() + 'static) -> Self {
        self.on_end = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind reduced motion to a value or getter.
    pub fn reduced_motion<M>(mut self, value: impl IntoValue<Option<bool>, M>) -> Self {
        self.reduced_motion = value.into_value();
        self
    }
}
impl PresencePillProps {
    /// Report mute changes.
    pub fn on_muted_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.muted = self.muted.on_change(f);
        self
    }
}
fn label(p: &PresencePillProps, word: &str) -> String {
    p.labels.get(word).cloned().unwrap_or_else(|| word.to_owned())
}

/// Compact or expanded session presence, with Escape available throughout.
pub fn presence_pill(p: PresencePillProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let muted = use_model(p.muted.clone());
        let (anchor, form, keys, body) = (p.anchor.clone(), p.clone(), p.clone(), p);
        div()
            .named("presence-pill")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .justify_content(move || match read(&anchor) {
                PresenceAnchor::Top => Justify::Start,
                PresenceAnchor::Center => Justify::Center,
                PresenceAnchor::Bottom => Justify::End,
            })
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Escape)
                    && read(&keys.state) != VoiceOrbState::Idle
                    && let Some(f) = &keys.on_end
                {
                    f.call(());
                    return true;
                }
                false
            })
            .child(dynamic_view(
                move || match read(&form.form) {
                    PresenceForm::Auto if read(&form.state) == VoiceOrbState::Idle => PresenceForm::Dot,
                    PresenceForm::Auto => PresenceForm::Pill,
                    x => x,
                },
                move |&form| {
                    let p = body.clone();
                    let orb = VoiceOrbProps {
                        state: p.state.clone(),
                        level: p.level.clone(),
                        input_level: p.input_level.clone(),
                        output_level: p.output_level.clone(),
                        simulate: p.simulate.clone(),
                        reduced_motion: p.reduced_motion.clone(),
                        ..VoiceOrbProps::default()
                    }
                    .size(if form == PresenceForm::Card {
                        VoiceOrbSize::Md
                    } else {
                        VoiceOrbSize::Sm
                    });
                    let core = p
                        .core
                        .as_ref()
                        .map_or_else(|| voice_orb(orb.clone()).into_element(), |f| f(orb.clone()));
                    if form == PresenceForm::Dot {
                        let f = p.on_start.clone();
                        return button(ButtonVariant::Outline, ButtonSize::IconLg)
                            .named("presence-pill-start")
                            .aria_label(Some(label(&p, "Start")))
                            .child(core)
                            .on_click(move |_| {
                                if let Some(f) = &f {
                                    f.call(());
                                }
                            })
                            .into_element();
                    }
                    let (words, tools, level, mute, end, state) = (
                        p.transcript.clone(),
                        p.tools.clone(),
                        p.input_level.clone(),
                        p.clone(),
                        p.clone(),
                        p,
                    );
                    div()
                        .role(Role::Group)
                        .padding(10.0)
                        .radius(move || {
                            if form == PresenceForm::Card {
                                c.get().radius.xl
                            } else {
                                999.0
                            }
                        })
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .background(move || Some(c.get().card))
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .child(core)
                                .child(
                                    text_bound(move || label(&state, read(&state.state).label()))
                                        .aria_live(Live::Polite),
                                )
                                .child(div().width(32.0).overflow_x(Overflow::Hidden).child(waveform(
                                    WaveformProps::default().level(move || read(&level).unwrap_or_default()),
                                )))
                                .child(
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .named("presence-pill-mute")
                                        .aria_checked(move || toggle(muted.get().unwrap_or_default()))
                                        .child(text_bound(move || {
                                            label(
                                                &mute,
                                                if muted.get().unwrap_or_default() {
                                                    "Unmute"
                                                } else {
                                                    "Mute"
                                                },
                                            )
                                        }))
                                        .on_click(move |_| muted.set(!muted.get_untracked().unwrap_or_default())),
                                )
                                .child(
                                    button(ButtonVariant::Destructive, ButtonSize::Sm)
                                        .named("presence-pill-end")
                                        .child(text(label(&end, "End")))
                                        .on_click(move |_| {
                                            if let Some(f) = &end.on_end {
                                                f.call(());
                                            }
                                        }),
                                ),
                        )
                        .child(show(
                            move || form == PresenceForm::Card,
                            move || {
                                let words = words.clone();
                                div().child(each(
                                    move || {
                                        let data = read(&words);
                                        let skip = data.len().saturating_sub(3);
                                        data.into_iter().enumerate().skip(skip).collect()
                                    },
                                    |r| r.0,
                                    move |row| {
                                        text_bound(move || {
                                            let line = row.item().1;
                                            format!("{} · {}", line.role, line.text)
                                        })
                                        .opacity(move || if row.item().1.final_text { 1.0 } else { 0.6 })
                                    },
                                ))
                            },
                        ))
                        .child(div().display(Display::Flex).gap(4.0).child(each(
                            move || read(&tools),
                            |t| t.id.clone(),
                            move |row| {
                                dynamic_view(
                                    move || row.item().state,
                                    move |&state| {
                                        let visible = Signal::new(true);
                                        if state == PresenceToolState::Done {
                                            gui::on_mounted(move || {
                                                clock::after(Duration::from_millis(1200), move || visible.set(false));
                                            });
                                        }
                                        show(
                                            move || visible.get(),
                                            move || {
                                                text_bound(move || {
                                                    let name = row.item().label;
                                                    let status = match state {
                                                        PresenceToolState::Running => "Running",
                                                        PresenceToolState::Done => "Done",
                                                        PresenceToolState::Error => "Error",
                                                    };
                                                    format!("{name} · {status}")
                                                })
                                                .text_size(11.0)
                                            },
                                        )
                                    },
                                )
                            },
                        )))
                        .into_element()
                },
            ))
    })
    .into_element()
}
