//! Live and recorded audio waveforms.
use crate::observability::parts::{Mark, Sketch, sketch};
use crate::{read, use_chatcn};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Div, Role, div};

/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WaveformVariant {
    /// Bars.
    #[default]
    Bars,
    /// Line.
    Line,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct WaveformProps {
    /// Variant.
    pub variant: Value<WaveformVariant>,
    /// Level.
    pub level: Value<f32>,
    /// Active.
    pub active: Value<bool>,
    /// Peaks.
    pub peaks: Value<Vec<f32>>,
    /// Progress.
    pub progress: Value<f32>,
    /// Bar width.
    pub bar_width: Value<Option<f32>>,
    /// Gap.
    pub gap: Value<f32>,
    /// Reduced motion.
    pub reduced_motion: Value<Option<bool>>,
    /// Label.
    pub label: Value<Option<String>>,
}

impl Default for WaveformProps {
    fn default() -> Self {
        Self {
            variant: Value::Fixed(WaveformVariant::Bars),
            level: Value::Fixed(0.0),
            active: Value::Fixed(true),
            peaks: Value::Fixed(Vec::new()),
            progress: Value::Fixed(0.0),
            bar_width: Value::Fixed(None),
            gap: Value::Fixed(2.0),
            reduced_motion: Value::Fixed(None),
            label: Value::Fixed(None),
        }
    }
}

impl WaveformProps {
    /// Bind variant to a value or getter.
    pub fn variant<M>(mut self, value: impl IntoValue<WaveformVariant, M>) -> Self {
        self.variant = value.into_value();
        self
    }

    /// Bind level to a value or getter.
    pub fn level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.level = value.into_value();
        self
    }

    /// Bind active to a value or getter.
    pub fn active<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.active = value.into_value();
        self
    }

    /// Bind peaks to a value or getter.
    pub fn peaks<M>(mut self, value: impl IntoValue<Vec<f32>, M>) -> Self {
        self.peaks = value.into_value();
        self
    }

    /// Bind progress to a value or getter.
    pub fn progress<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.progress = value.into_value();
        self
    }

    /// Bind bar width to a value or getter.
    pub fn bar_width<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.bar_width = value.into_value();
        self
    }

    /// Bind gap to a value or getter.
    pub fn gap<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.gap = value.into_value();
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

pub(crate) fn unit(value: f32) -> f32 {
    if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 }
}

pub(crate) fn fraction(index: usize, count: usize) -> f32 {
    f32::from(u16::try_from(index).unwrap_or(u16::MAX)) / f32::from(u16::try_from(count.max(1)).unwrap_or(u16::MAX))
}

/// Draw samples in their original order, highlighting the elapsed portion.
pub fn waveform(p: WaveformProps) -> Div {
    let c = use_chatcn();
    let name = p.clone();
    div()
        .named("waveform")
        .position(Position::Relative)
        .width(240.0)
        .height(32.0)
        .role(Role::Image)
        .aria_label(move || {
            read(&name.label).or_else(|| {
                Some(if !read(&name.peaks).is_empty() {
                    format!("{:.0}% played", unit(read(&name.progress)) * 100.0)
                } else if read(&name.active) {
                    "Input level".to_owned()
                } else {
                    "Idle".to_owned()
                })
            })
        })
        .child(sketch(move || {
            let mut peaks = read(&p.peaks);
            let recorded = !peaks.is_empty();
            if !recorded {
                let level = if read(&p.active) { unit(read(&p.level)) } else { 0.0 };
                peaks = (0..32)
                    .map(|i| level * (0.35 + 0.65 * (fraction(i, 32) * 23.0).sin().abs()))
                    .collect();
            }
            let palette = c.get();
            let n = peaks.len();
            let line = read(&p.variant) == WaveformVariant::Line;
            let width = read(&p.bar_width).unwrap_or(if line { 1.5 } else { 3.0 }).max(0.5);
            let progress = unit(read(&p.progress));
            let gap = read(&p.gap).max(0.0);
            let mut previous = (0.0, 0.5);
            let marks = peaks
                .into_iter()
                .enumerate()
                .map(|(i, peak)| {
                    let space = fraction(1, n) * 240.0;
                    let x = fraction(i, n) + fraction(1, n) * 0.5;
                    let h = 0.02 + unit(peak) * 0.43;
                    let color = if !recorded || x <= progress {
                        palette.fg
                    } else {
                        palette.fg_subtle.opacity(0.45)
                    };
                    let point = (x, 0.5 + if i % 2 == 0 { h } else { -h });
                    let pts = if line {
                        let from = previous;
                        previous = point;
                        vec![from, point]
                    } else {
                        vec![(x, 0.5 - h), (x, 0.5 + h)]
                    };
                    Mark::Line {
                        pts,
                        color,
                        width: if line { width } else { width.min((space - gap).max(0.5)) },
                        dash: None,
                    }
                })
                .collect();
            Sketch { marks, relative: true }
        }))
}
