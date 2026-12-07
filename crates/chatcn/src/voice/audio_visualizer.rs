//! Audio energy in five forms.
use super::waveform::{fraction, unit};
use crate::observability::parts::{Mark, Sketch, sketch};
use crate::{read, use_chatcn};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Div, Role, div};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AudioVisualizerVariant {
    /// Bars.
    #[default]
    Bars,
    /// Radial.
    Radial,
    /// Grid.
    Grid,
    /// Line.
    Line,
    /// Dots.
    Dots,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AudioVisualizerState {
    /// Speaking.
    #[default]
    Speaking,
    /// Idle.
    Idle,
    /// Connecting.
    Connecting,
    /// Listening.
    Listening,
    /// Thinking.
    Thinking,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct AudioVisualizerProps {
    /// Variant.
    pub variant: Value<AudioVisualizerVariant>,
    /// State.
    pub state: Value<AudioVisualizerState>,
    /// Level.
    pub level: Value<f32>,
    /// Bands.
    pub bands: Value<Vec<f32>>,
    /// Count.
    pub count: Value<Option<usize>>,
    /// Reduced motion.
    pub reduced_motion: Value<Option<bool>>,
    /// Label.
    pub label: Value<Option<String>>,
}

impl Default for AudioVisualizerProps {
    fn default() -> Self {
        Self {
            variant: Value::Fixed(AudioVisualizerVariant::Bars),
            state: Value::Fixed(AudioVisualizerState::Speaking),
            level: Value::Fixed(0.45),
            bands: Value::Fixed(Vec::new()),
            count: Value::Fixed(None),
            reduced_motion: Value::Fixed(None),
            label: Value::Fixed(None),
        }
    }
}

impl AudioVisualizerProps {
    /// Bind variant to a value or getter.
    pub fn variant<M>(mut self, value: impl IntoValue<AudioVisualizerVariant, M>) -> Self {
        self.variant = value.into_value();
        self
    }

    /// Bind state to a value or getter.
    pub fn state<M>(mut self, value: impl IntoValue<AudioVisualizerState, M>) -> Self {
        self.state = value.into_value();
        self
    }

    /// Bind level to a value or getter.
    pub fn level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.level = value.into_value();
        self
    }

    /// Bind bands to a value or getter.
    pub fn bands<M>(mut self, value: impl IntoValue<Vec<f32>, M>) -> Self {
        self.bands = value.into_value();
        self
    }

    /// Bind count to a value or getter.
    pub fn count<M>(mut self, value: impl IntoValue<Option<usize>, M>) -> Self {
        self.count = value.into_value();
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
}

/// Present an audio spectrum as a single image to assistive technology.
pub fn audio_visualizer(p: AudioVisualizerProps) -> Div {
    let label = p.clone();
    let c = use_chatcn();
    div()
        .named("audio-visualizer")
        .position(Position::Relative)
        .width(112.0)
        .height(80.0)
        .role(Role::Image)
        .aria_label(move || read(&label.label).or_else(|| Some(format!("Audio: {:?}", read(&label.state)))))
        .child(sketch(move || {
            use AudioVisualizerVariant::{Bars, Dots, Grid, Line, Radial};
            let variant = read(&p.variant);
            let bands = read(&p.bands);
            let count = read(&p.count)
                .unwrap_or(match variant {
                    Bars => 7,
                    Dots => 9,
                    Grid => 16,
                    Line => 40,
                    Radial => 48,
                })
                .clamp(1, 512);
            let state = read(&p.state);
            let mut marks = Vec::new();
            for i in 0..count {
                let f = (fraction(i, count) + fraction(1, count) * 0.5).min(1.0);
                let level = match state {
                    AudioVisualizerState::Idle => 0.0,
                    AudioVisualizerState::Connecting => 0.14,
                    AudioVisualizerState::Thinking => 0.24,
                    _ => unit(
                        bands
                            .get(i)
                            .copied()
                            .unwrap_or_else(|| read(&p.level) * (0.5 + 0.5 * (f * 8.0).sin().abs())),
                    ),
                };
                let h = 0.015 + 0.4 * level;
                let color = c.get().fg.opacity(0.35 + 0.65 * level);
                let stroke = |pts, width| Mark::Line {
                    pts,
                    color,
                    width,
                    dash: None,
                };
                match variant {
                    Bars => marks.push(stroke(
                        vec![(f, 0.5 - h), (f, 0.5 + h)],
                        (fraction(1, count) * 70.0).min(8.0),
                    )),
                    Dots => marks.push(Mark::Dot {
                        at: (f, 0.5),
                        r: 1.5 + 3.0 * level,
                        color,
                    }),
                    Grid => {
                        for j in -3_i16..=3 {
                            let tone = if f32::from(j.abs()) <= level * 3.5 {
                                color
                            } else {
                                c.get().border
                            };
                            marks.push(Mark::Dot {
                                at: (f, 0.5 + f32::from(j) * 0.09),
                                r: 1.6,
                                color: tone,
                            });
                        }
                    }
                    Radial => {
                        let (y, x) = (f * std::f32::consts::TAU).sin_cos();
                        marks.push(stroke(
                            vec![
                                (0.5 + x * 0.22, 0.5 + y * 0.30),
                                (0.5 + x * (0.23 + h * 0.32), 0.5 + y * (0.32 + h * 0.45)),
                            ],
                            1.5,
                        ));
                    }
                    Line => marks.push(stroke(
                        vec![
                            (f, 0.5 - h * (f * std::f32::consts::PI).sin()),
                            (f, 0.5 + h * (f * std::f32::consts::PI).sin()),
                        ],
                        3.2,
                    )),
                }
            }
            Sketch { marks, relative: true }
        }))
}
