//! ASCII orb.

use super::stipple_orb::{OrbPaint, paint_orb};
use super::voice_orb::{VoiceOrbSize, VoiceOrbState};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};

/// Inputs and callbacks for ascii orb.
#[derive(Clone)]
#[non_exhaustive]
pub struct AsciiOrbProps {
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
    columns: Value<Option<u16>>,
    ramp: Value<String>,
}

impl Default for AsciiOrbProps {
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
            columns: Value::Fixed(None),
            ramp: Value::Fixed(" .:-=+*#%@".to_owned()),
        }
    }
}

impl AsciiOrbProps {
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

    /// Sets columns.
    #[must_use]
    pub fn columns<M>(mut self, value: impl IntoValue<Option<u16>, M>) -> Self {
        self.columns = value.into_value();
        self
    }

    /// Sets ramp.
    #[must_use]
    pub fn ramp<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.ramp = value.into_value();
        self
    }
}

/// Mounts ascii orb.
#[must_use]
pub fn ascii_orb(props: AsciiOrbProps) -> Element {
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
        let columns = gui::Computed::new(super::parts::live(&props.columns));
        let ramp = gui::Computed::new(super::parts::live(&props.ramp));
        let p = super::voice_orb::VoiceOrbProps::default()
            .state(move || state.get())
            .size(move || size.get())
            .level(move || level.get())
            .input_level(move || input_level.get())
            .output_level(move || output_level.get())
            .simulate(move || simulate.get())
            .reduced_motion(move || reduced_motion.get())
            .label(move || label.get());
        paint_orb("ascii-orb", p, paused, ink, pause_control, move || OrbPaint::Ascii {
            columns: columns.get(),
            ramp: ramp.get(),
        })
    })
    .into_element()
}
