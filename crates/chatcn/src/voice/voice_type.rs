//! Voice typography that expresses emphasis and transcription confidence.
use super::waveform::unit;
use crate::{read, use_chatcn};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Div, div};
use gui::{span, text_spans};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceTypeAxis {
    /// Auto.
    #[default]
    Auto,
    /// Variable.
    Variable,
    /// Steps.
    Steps,
}
/// One recognized word.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VoiceTypeWord {
    /// Original spelling.
    pub text: String,
    /// Normalized loudness.
    pub loudness: Option<f32>,
    /// Recognition confidence.
    pub confidence: Option<f32>,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct VoiceTypeProps {
    /// Words.
    pub words: Value<Vec<VoiceTypeWord>>,
    /// Current.
    pub current: Value<String>,
    /// Level.
    pub level: Value<Option<f32>>,
    /// Range.
    pub range: Value<(u16, u16)>,
    /// Done.
    pub done: Value<bool>,
    /// Simulate.
    pub simulate: Value<bool>,
    /// Axis.
    pub axis: Value<VoiceTypeAxis>,
    /// Reduced motion.
    pub reduced_motion: Value<Option<bool>>,
}

impl Default for VoiceTypeProps {
    fn default() -> Self {
        Self {
            words: Value::Fixed(Vec::new()),
            current: Value::Fixed(String::new()),
            level: Value::Fixed(None),
            range: Value::Fixed((300, 800)),
            done: Value::Fixed(false),
            simulate: Value::Fixed(false),
            axis: Value::Fixed(VoiceTypeAxis::Auto),
            reduced_motion: Value::Fixed(None),
        }
    }
}

impl VoiceTypeProps {
    /// Bind words to a value or getter.
    pub fn words<M>(mut self, value: impl IntoValue<Vec<VoiceTypeWord>, M>) -> Self {
        self.words = value.into_value();
        self
    }

    /// Bind current to a value or getter.
    pub fn current<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.current = value.into_value();
        self
    }

    /// Bind level to a value or getter.
    pub fn level<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.level = value.into_value();
        self
    }

    /// Bind range to a value or getter.
    pub fn range<M>(mut self, value: impl IntoValue<(u16, u16), M>) -> Self {
        self.range = value.into_value();
        self
    }

    /// Bind done to a value or getter.
    pub fn done<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.done = value.into_value();
        self
    }

    /// Bind simulate to a value or getter.
    pub fn simulate<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.simulate = value.into_value();
        self
    }

    /// Bind axis to a value or getter.
    pub fn axis<M>(mut self, value: impl IntoValue<VoiceTypeAxis, M>) -> Self {
        self.axis = value.into_value();
        self
    }

    /// Bind reduced motion to a value or getter.
    pub fn reduced_motion<M>(mut self, value: impl IntoValue<Option<bool>, M>) -> Self {
        self.reduced_motion = value.into_value();
        self
    }
}

fn weight(range: (u16, u16), level: f32, steps: bool) -> u16 {
    let step = if steps {
        (unit(level) * 4.0).round() / 4.0
    } else {
        unit(level)
    };
    let start = range.0.clamp(1, 1000);
    let end = range.1.clamp(1, 1000);
    let distance = end.abs_diff(start);
    let amount = (f32::from(distance) * step).round();
    let advance = amount.to_string().parse::<u16>().unwrap_or_default();
    if start <= end {
        start.saturating_add(advance)
    } else {
        start.saturating_sub(advance)
    }
}

/// Render final and interim words in reading order.
pub fn voice_type(p: VoiceTypeProps) -> Div {
    let c = use_chatcn();
    div().named("voice-type").child(
        text_spans(move || {
            let done = read(&p.done);
            let range = read(&p.range);
            let steps = read(&p.axis) == VoiceTypeAxis::Steps;
            let tokens = c.get();
            let mut spans: Vec<_> = read(&p.words)
                .into_iter()
                .map(|w| {
                    let uncertain = !done && w.confidence.is_some_and(|v| v < 0.6);
                    span(format!("{} ", w.text))
                        .font_weight(weight(range, w.loudness.unwrap_or(0.25), steps))
                        .text_color(if uncertain { tokens.fg_muted } else { tokens.fg })
                })
                .collect();
            let level = read(&p.level).unwrap_or(if read(&p.simulate) { 0.45 } else { 0.25 });
            spans.push(
                span(read(&p.current))
                    .font_weight(weight(range, level, steps))
                    .text_color(tokens.fg),
            );
            spans
        })
        .text_size(24.0),
    )
}
