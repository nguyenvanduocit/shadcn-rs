//! Pixel orb.

use super::stipple_orb::{OrbPaint, paint_orb};
use super::voice_orb::{VoiceOrbSize, VoiceOrbState};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};

/// Inputs and callbacks for pixel orb.
#[derive(Clone)]
#[non_exhaustive]
pub struct PixelOrbProps {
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
    cells: Value<Option<u16>>,
    cell_radius: Value<f32>,
    cell_gap: Value<f32>,
}

impl Default for PixelOrbProps {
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
            cells: Value::Fixed(None),
            cell_radius: Value::Fixed(0.3),
            cell_gap: Value::Fixed(0.16),
        }
    }
}

impl PixelOrbProps {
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

    /// Sets cells.
    #[must_use]
    pub fn cells<M>(mut self, value: impl IntoValue<Option<u16>, M>) -> Self {
        self.cells = value.into_value();
        self
    }

    /// Sets cell radius.
    #[must_use]
    pub fn cell_radius<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.cell_radius = value.into_value();
        self
    }

    /// Sets cell gap.
    #[must_use]
    pub fn cell_gap<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.cell_gap = value.into_value();
        self
    }
}

/// Mounts pixel orb.
#[must_use]
pub fn pixel_orb(props: PixelOrbProps) -> Element {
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
        let cells = gui::Computed::new(super::parts::live(&props.cells));
        let cell_radius = gui::Computed::new(super::parts::live(&props.cell_radius));
        let cell_gap = gui::Computed::new(super::parts::live(&props.cell_gap));
        let p = super::voice_orb::VoiceOrbProps::default()
            .state(move || state.get())
            .size(move || size.get())
            .level(move || level.get())
            .input_level(move || input_level.get())
            .output_level(move || output_level.get())
            .simulate(move || simulate.get())
            .reduced_motion(move || reduced_motion.get())
            .label(move || label.get());
        paint_orb("pixel-orb", p, paused, ink, pause_control, move || OrbPaint::Pixel {
            cells: cells.get(),
            radius: cell_radius.get(),
            gap: cell_gap.get(),
        })
    })
    .into_element()
}
