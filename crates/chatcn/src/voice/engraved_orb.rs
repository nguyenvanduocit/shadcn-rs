//! A hatched voice orb with a local or host-owned pause control.
use super::voice_orb::{VoiceOrbProps, VoiceOrbSize, VoiceOrbState, animated_energy, orb_moves, sphere, voice_phase};
use crate::observability::parts::sketch;
use crate::{read, use_chatcn};
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Element, div, text_bound};
use gui::{Color, Role};
use shadcn::{ButtonSize, ButtonVariant, button};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EngravedOrbRenderer {
    /// Auto.
    #[default]
    Auto,
    /// Web Gl.
    WebGl,
    /// Two D.
    TwoD,
    /// Canvas.
    Canvas,
    /// Svg.
    Svg,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct EngravedOrbProps {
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
    /// Size.
    pub size: Value<VoiceOrbSize>,
    /// Renderer.
    pub renderer: Value<EngravedOrbRenderer>,
    /// Reduced motion.
    pub reduced_motion: Value<Option<bool>>,
    /// Label.
    pub label: Value<Option<String>>,
    /// Ink.
    pub ink: Value<Option<Color>>,
    /// Paused.
    pub paused: Bind<bool>,
    /// Pause control.
    pub pause_control: Value<Option<bool>>,
    /// Lines.
    pub lines: Value<Option<usize>>,
    /// Cross.
    pub cross: Value<bool>,
    /// Bands.
    pub bands: Value<Vec<f32>>,
}

impl Default for EngravedOrbProps {
    fn default() -> Self {
        Self {
            state: Value::Fixed(VoiceOrbState::Idle),
            level: Value::Fixed(None),
            input_level: Value::Fixed(None),
            output_level: Value::Fixed(None),
            simulate: Value::Fixed(false),
            size: Value::Fixed(VoiceOrbSize::Lg),
            renderer: Value::Fixed(EngravedOrbRenderer::Auto),
            reduced_motion: Value::Fixed(None),
            label: Value::Fixed(None),
            ink: Value::Fixed(None),
            paused: Bind::default(),
            pause_control: Value::Fixed(None),
            lines: Value::Fixed(None),
            cross: Value::Fixed(true),
            bands: Value::Fixed(Vec::new()),
        }
    }
}

impl EngravedOrbProps {
    setters!(paused: Bind<bool>);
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

    /// Bind size to a value or getter.
    pub fn size<M>(mut self, value: impl IntoValue<VoiceOrbSize, M>) -> Self {
        self.size = value.into_value();
        self
    }

    /// Bind renderer to a value or getter.
    pub fn renderer<M>(mut self, value: impl IntoValue<EngravedOrbRenderer, M>) -> Self {
        self.renderer = value.into_value();
        self
    }

    /// Bind reduced motion to a value or getter.
    pub fn reduced_motion<M>(mut self, value: impl IntoValue<Option<bool>, M>) -> Self {
        self.reduced_motion = value.into_value();
        self
    }

    /// Bind label to a value or getter.
    pub fn label<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.label = value.into_value();
        self
    }

    /// Bind ink to a value or getter.
    pub fn ink<M>(mut self, value: impl IntoValue<Option<Color>, M>) -> Self {
        self.ink = value.into_value();
        self
    }

    /// Bind pause control to a value or getter.
    pub fn pause_control<M>(mut self, value: impl IntoValue<Option<bool>, M>) -> Self {
        self.pause_control = value.into_value();
        self
    }

    /// Bind lines to a value or getter.
    pub fn lines<M>(mut self, value: impl IntoValue<Option<usize>, M>) -> Self {
        self.lines = value.into_value();
        self
    }

    /// Bind cross to a value or getter.
    pub fn cross<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.cross = value.into_value();
        self
    }

    /// Bind bands to a value or getter.
    pub fn bands<M>(mut self, value: impl IntoValue<Vec<f32>, M>) -> Self {
        self.bands = value.into_value();
        self
    }
}

impl EngravedOrbProps {
    /// Initial pause state when the component owns playback.
    pub fn default_paused(mut self, value: bool) -> Self {
        self.paused = self.paused.with_default(value);
        self
    }
    /// Observe pause and resume.
    pub fn on_paused_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.paused = self.paused.on_change(f);
        self
    }
}

/// Draw the engraved orb and its optional pause toggle.
pub fn engraved_orb(p: EngravedOrbProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let paused = use_model(p.paused.clone());
        let (w, h, name, control, picture) = (p.size.clone(), p.size.clone(), p.clone(), p.clone(), p.clone());
        let levels = VoiceOrbProps {
            state: p.state.clone(),
            input_level: p.input_level.clone(),
            output_level: p.output_level.clone(),
            level: p.level.clone(),
            simulate: p.simulate.clone(),
            reduced_motion: p.reduced_motion,
            ..VoiceOrbProps::default()
        };
        let animation = levels.clone();
        let phase = voice_phase(move || !paused.get().unwrap_or_default() && orb_moves(&animation));
        div()
            .named("engraved-orb")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .align_items(Align::Center)
            .child(
                div()
                    .position(Position::Relative)
                    .width(move || read(&w).px())
                    .height(move || read(&h).px())
                    .role(Role::Image)
                    .aria_label(move || {
                        read(&name.label).or_else(|| Some(format!("Voice: {}", read(&name.state).label())))
                    })
                    .child(sketch(move || {
                        let size = read(&picture.size).px();
                        let lines = read(&picture.lines).unwrap_or(if size <= 40.0 {
                            9
                        } else if size <= 72.0 {
                            14
                        } else if size <= 144.0 {
                            22
                        } else {
                            30
                        });
                        let bands = read(&picture.bands);
                        let t = if orb_moves(&levels) { phase.get() } else { 0.0 };
                        let force = (animated_energy(&levels, t)
                            + bands.into_iter().take(8).map(super::waveform::unit).sum::<f32>() / 8.0)
                            .min(1.0);
                        sphere(
                            read(&picture.state),
                            force,
                            read(&picture.ink).unwrap_or_else(|| c.get().fg),
                            lines.clamp(1, 96),
                            read(&picture.cross),
                            t,
                        )
                    })),
            )
            .child(show(
                move || read(&control.pause_control).unwrap_or_else(|| read(&control.size).px() >= 120.0),
                move || {
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("engraved-orb-pause")
                        .child(text_bound(move || {
                            if paused.get().unwrap_or_default() {
                                "Resume"
                            } else {
                                "Pause"
                            }
                            .to_owned()
                        }))
                        .on_click(move |_| paused.set(!paused.get_untracked().unwrap_or_default()))
                },
            ))
    })
    .into_element()
}
