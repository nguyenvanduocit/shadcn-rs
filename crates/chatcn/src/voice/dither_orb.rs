//! Dither orb.

use super::stipple_orb::{OrbPaint, paint_orb};
use super::voice_orb::{VoiceOrbRenderer, VoiceOrbSize, VoiceOrbState};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
/// Shape of the dithered orb.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DitherForm {
    /// A spherical form.
    #[default]
    Sphere,
    /// A ring-shaped form.
    Torus,
    /// A capsule-shaped form.
    Capsule,
    /// A cube-shaped form.
    Cube,
}
/// Number of tones in the orb’s dither palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DitherTones {
    /// Use two tones.
    #[default]
    Two,
    /// Use three tones.
    Three,
    /// Use four tones.
    Four,
}
/// Dithering pattern used by the orb.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DitherAlgorithm {
    /// Use a four-by-four Bayer matrix.
    #[default]
    Bayer4,
    /// Use an eight-by-eight Bayer matrix.
    Bayer8,
    /// Use a blue-noise pattern.
    BlueNoise,
}

/// Inputs and callbacks for dither orb.
#[derive(Clone)]
#[non_exhaustive]
pub struct DitherOrbProps {
    state: Value<VoiceOrbState>,
    level: Value<Option<f32>>,
    input_level: Value<Option<f32>>,
    output_level: Value<Option<f32>>,
    simulate: Value<bool>,
    size: Value<VoiceOrbSize>,
    reduced_motion: Value<Option<bool>>,
    label: Value<Option<String>>,
    ink: Value<Option<gui::Color>>,
    paused: gui::Bind<bool>,
    pause_control: Value<Option<bool>>,
    renderer: Value<VoiceOrbRenderer>,
    pixel_size: Value<Option<f32>>,
    form: Value<DitherForm>,
    levels: Value<DitherTones>,
    algorithm: Value<DitherAlgorithm>,
}

impl Default for DitherOrbProps {
    fn default() -> Self {
        Self {
            state: Value::Fixed(VoiceOrbState::Idle),
            level: Value::Fixed(None),
            input_level: Value::Fixed(None),
            output_level: Value::Fixed(None),
            simulate: Value::Fixed(false),
            size: Value::Fixed(VoiceOrbSize::Lg),
            reduced_motion: Value::Fixed(None),
            label: Value::Fixed(None),
            ink: Value::Fixed(None),
            paused: gui::Bind::default_value(false),
            pause_control: Value::Fixed(None),
            renderer: Value::Fixed(VoiceOrbRenderer::Auto),
            pixel_size: Value::Fixed(None),
            form: Value::Fixed(DitherForm::Sphere),
            levels: Value::Fixed(DitherTones::Two),
            algorithm: Value::Fixed(DitherAlgorithm::Bayer4),
        }
    }
}

impl DitherOrbProps {
    /// Sets state.
    #[must_use]
    pub fn state<M>(mut self, value: impl IntoValue<VoiceOrbState, M>) -> Self {
        self.state = value.into_value();
        self
    }

    /// Sets level.
    #[must_use]
    pub fn level<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.level = value.into_value();
        self
    }

    /// Sets input level.
    #[must_use]
    pub fn input_level<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.input_level = value.into_value();
        self
    }

    /// Sets output level.
    #[must_use]
    pub fn output_level<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.output_level = value.into_value();
        self
    }

    /// Sets simulate.
    #[must_use]
    pub fn simulate<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.simulate = value.into_value();
        self
    }

    /// Sets size.
    #[must_use]
    pub fn size<M>(mut self, value: impl IntoValue<VoiceOrbSize, M>) -> Self {
        self.size = value.into_value();
        self
    }

    /// Sets reduced motion.
    #[must_use]
    pub fn reduced_motion<M>(mut self, value: impl IntoValue<Option<bool>, M>) -> Self {
        self.reduced_motion = value.into_value();
        self
    }

    /// Sets label.
    #[must_use]
    pub fn label<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.label = value.into_value();
        self
    }

    /// Sets ink.
    #[must_use]
    pub fn ink<M>(mut self, value: impl IntoValue<Option<gui::Color>, M>) -> Self {
        self.ink = value.into_value();
        self
    }

    /// Initial pause state when the caller leaves it uncontrolled.
    #[must_use]
    pub fn default_paused(mut self, value: bool) -> Self {
        self.paused = self.paused.with_default(value);
        self
    }

    /// Reports pause and resume.
    #[must_use]
    pub fn on_paused_change(mut self, value: impl Into<gui::Callback<bool>>) -> Self {
        self.paused = self.paused.on_change(value);
        self
    }

    /// Sets paused.
    #[must_use]
    pub fn paused(mut self, value: gui::Bind<bool>) -> Self {
        self.paused = value;
        self
    }

    /// Sets pause control.
    #[must_use]
    pub fn pause_control<M>(mut self, value: impl IntoValue<Option<bool>, M>) -> Self {
        self.pause_control = value.into_value();
        self
    }

    /// Sets renderer.
    #[must_use]
    pub fn renderer<M>(mut self, value: impl IntoValue<VoiceOrbRenderer, M>) -> Self {
        self.renderer = value.into_value();
        self
    }

    /// Sets pixel size.
    #[must_use]
    pub fn pixel_size<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.pixel_size = value.into_value();
        self
    }

    /// Sets form.
    #[must_use]
    pub fn form<M>(mut self, value: impl IntoValue<DitherForm, M>) -> Self {
        self.form = value.into_value();
        self
    }

    /// Sets levels.
    #[must_use]
    pub fn levels<M>(mut self, value: impl IntoValue<DitherTones, M>) -> Self {
        self.levels = value.into_value();
        self
    }

    /// Sets algorithm.
    #[must_use]
    pub fn algorithm<M>(mut self, value: impl IntoValue<DitherAlgorithm, M>) -> Self {
        self.algorithm = value.into_value();
        self
    }
}

/// Mounts dither orb.
#[must_use]
pub fn dither_orb(props: DitherOrbProps) -> Element {
    gui::once::component(move || {
        let state = gui::Computed::new(super::parts::live(&props.state));
        let level = gui::Computed::new(super::parts::live(&props.level));
        let input_level = gui::Computed::new(super::parts::live(&props.input_level));
        let output_level = gui::Computed::new(super::parts::live(&props.output_level));
        let simulate = gui::Computed::new(super::parts::live(&props.simulate));
        let size = gui::Computed::new(super::parts::live(&props.size));
        let reduced_motion = gui::Computed::new(super::parts::live(&props.reduced_motion));
        let label = gui::Computed::new(super::parts::live(&props.label));
        let ink = gui::Computed::new(super::parts::live(&props.ink));
        let paused = props.paused;
        let pause_control = gui::Computed::new(super::parts::live(&props.pause_control));
        let pixel_size = gui::Computed::new(super::parts::live(&props.pixel_size));
        let form = gui::Computed::new(super::parts::live(&props.form));
        let levels = gui::Computed::new(super::parts::live(&props.levels));
        let algorithm = gui::Computed::new(super::parts::live(&props.algorithm));
        let p = super::voice_orb::VoiceOrbProps::default()
            .state(move || state.get())
            .size(move || size.get())
            .level(move || level.get())
            .input_level(move || input_level.get())
            .output_level(move || output_level.get())
            .simulate(move || simulate.get())
            .reduced_motion(move || reduced_motion.get())
            .label(move || label.get());
        paint_orb("dither-orb", p, paused, ink, pause_control, move || OrbPaint::Dither {
            pixel: pixel_size.get(),
            form: form.get(),
            tones: levels.get(),
            algorithm: algorithm.get(),
        })
    })
    .into_element()
}
