//! Run an application-owned test call and read its transcript and checks.
use std::rc::Rc;

use super::{
    mic_selector::{AudioDevice, devices},
    transcript::{TranscriptProps, TranscriptRole, TranscriptSegment, transcript},
};
use crate::{read, use_chatcn};
use gui::component::each;
use gui::component::once::component;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Live};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CallSimulatorStatus {
    /// Idle.
    #[default]
    Idle,
    /// Running.
    Running,
    /// Done.
    Done,
    /// Error.
    Error,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SimCheckStatus {
    /// Pending.
    #[default]
    Pending,
    /// Passed.
    Passed,
    /// Failed.
    Failed,
}

/// A test caller to use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CallPersona {
    /// Stable persona id.
    pub id: String,
    /// Display name.
    pub label: String,
}
/// A turn from the test call.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SimTurn {
    /// Utterance id.
    pub id: String,
    /// Speaker name.
    pub speaker: String,
    /// Turn contents.
    pub text: String,
}
/// One check reported by the simulation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SimCheck {
    /// Stable check id.
    pub id: String,
    /// Requirement being checked.
    pub label: String,
    /// Latest result.
    pub status: SimCheckStatus,
    /// Explanation of the result.
    pub note: Option<String>,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct CallSimulatorProps {
    /// Personas.
    pub personas: Value<Vec<CallPersona>>,
    /// Persona.
    pub persona: Bind<Option<String>>,
    /// Transcript.
    pub transcript: Value<Vec<SimTurn>>,
    /// Checks.
    pub checks: Value<Vec<SimCheck>>,
    /// Status.
    pub status: Value<CallSimulatorStatus>,
    /// On run.
    pub on_run: Option<Callback<()>>,
    /// Error.
    pub error: Value<String>,
}

impl Default for CallSimulatorProps {
    fn default() -> Self {
        Self {
            personas: Value::Fixed(Vec::new()),
            persona: Bind::default(),
            transcript: Value::Fixed(Vec::new()),
            checks: Value::Fixed(Vec::new()),
            status: Value::Fixed(CallSimulatorStatus::Idle),
            on_run: None,
            error: Value::Fixed("".to_owned()),
        }
    }
}

impl CallSimulatorProps {
    setters!(persona: Bind<Option<String>>);
    /// Bind personas to a value or getter.
    pub fn personas<M>(mut self, value: impl IntoValue<Vec<CallPersona>, M>) -> Self {
        self.personas = value.into_value();
        self
    }

    /// Bind transcript to a value or getter.
    pub fn transcript<M>(mut self, value: impl IntoValue<Vec<SimTurn>, M>) -> Self {
        self.transcript = value.into_value();
        self
    }

    /// Bind checks to a value or getter.
    pub fn checks<M>(mut self, value: impl IntoValue<Vec<SimCheck>, M>) -> Self {
        self.checks = value.into_value();
        self
    }

    /// Bind status to a value or getter.
    pub fn status<M>(mut self, value: impl IntoValue<CallSimulatorStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Register the run handler.
    pub fn on_run(mut self, f: impl Fn() + 'static) -> Self {
        self.on_run = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind error to a value or getter.
    pub fn error<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error = value.into_value();
        self
    }
}
impl CallSimulatorProps {
    /// Observe persona changes.
    pub fn on_persona_change(mut self, f: impl Into<Callback<Option<String>>>) -> Self {
        self.persona = self.persona.on_change(f);
        self
    }
}

/// Show the current test result and issue run requests.
pub fn call_simulator(p: CallSimulatorProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let (personas, status, disabled, checks, score, error) = (
            p.personas.clone(),
            p.status.clone(),
            p.status.clone(),
            p.checks.clone(),
            p.checks.clone(),
            p.clone(),
        );
        let f = p.on_run.clone();
        let turns = p.transcript.clone();
        div()
            .named("call-simulator")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .child(
                div()
                    .display(Display::Flex)
                    .gap(8.0)
                    .align_items(Align::Center)
                    .child(devices(
                        p.persona,
                        Value::Bound(Rc::new(move || {
                            read(&personas)
                                .into_iter()
                                .map(|v| AudioDevice {
                                    device_id: v.id,
                                    label: v.label,
                                })
                                .collect()
                        })),
                        Value::Bound(Rc::new(move || read(&disabled) == CallSimulatorStatus::Running)),
                        "Choose persona".into(),
                    ))
                    .child(
                        button(ButtonVariant::Default, ButtonSize::Sm)
                            .named("call-simulator-run")
                            .disabled(move || read(&status) == CallSimulatorStatus::Running)
                            .child(text("Run test call"))
                            .on_click(move |_| {
                                if let Some(f) = &f {
                                    f.call(());
                                }
                            }),
                    ),
            )
            .child(transcript(
                TranscriptProps::default()
                    .label("Test call transcript".to_owned())
                    .show_timestamps(false)
                    .segments(move || {
                        read(&turns)
                            .into_iter()
                            .map(|v| TranscriptSegment {
                                id: v.id,
                                role: TranscriptRole::Assistant,
                                speaker: Some(v.speaker),
                                text: v.text,
                                ..Default::default()
                            })
                            .collect::<Vec<_>>()
                    }),
            ))
            .child(div().aria_live(Live::Polite).child(text_bound(move || {
                let data = read(&score);
                let passed = data.iter().filter(|x| x.status == SimCheckStatus::Passed).count();
                format!("{passed}/{} checks passed", data.len())
            })))
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(each(
                        move || read(&checks),
                        |e| e.id.clone(),
                        move |row| {
                            text_bound(move || {
                                let r = row.item();
                                let state = match r.status {
                                    SimCheckStatus::Pending => "Pending",
                                    SimCheckStatus::Passed => "Passed",
                                    SimCheckStatus::Failed => "Failed",
                                };
                                format!("{state} · {} {}", r.label, r.note.unwrap_or_default())
                            })
                        },
                    )),
            )
            .child(
                text_bound(move || {
                    if read(&error.status) == CallSimulatorStatus::Error {
                        read(&error.error)
                    } else {
                        String::new()
                    }
                })
                .text_color(move || c.get().status.red.fg),
            )
    })
    .into_element()
}
