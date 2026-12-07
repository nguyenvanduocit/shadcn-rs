//! A vector voice meter with separate input and output levels.
use super::waveform::{fraction, unit};
use crate::observability::parts::{Mark, Sketch, sketch};
use crate::{read, use_chatcn};
use gui::clock::{self, TimerId};
use gui::component::once::component;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Color, Element, Role, Signal, div};
use std::{cell::Cell, rc::Rc, time::Duration};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceOrbState {
    /// Idle.
    #[default]
    Idle,
    /// Connecting.
    Connecting,
    /// Listening.
    Listening,
    /// Thinking.
    Thinking,
    /// Speaking.
    Speaking,
    /// Interrupted.
    Interrupted,
    /// Muted.
    Muted,
    /// Error.
    Error,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceOrbRenderer {
    /// Auto.
    #[default]
    Auto,
    /// Canvas.
    Canvas,
    /// Svg.
    Svg,
}

/// Orb dimensions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum VoiceOrbSize {
    /// 40 pixels.
    Sm,
    /// 72 pixels.
    Md,
    /// 144 pixels.
    #[default]
    Lg,
    /// 224 pixels.
    Xl,
    /// Explicit size in pixels.
    Pixels(f32),
}

impl VoiceOrbSize {
    pub(crate) fn px(self) -> f32 {
        match self {
            Self::Sm => 40.0,
            Self::Md => 72.0,
            Self::Lg => 144.0,
            Self::Xl => 224.0,
            Self::Pixels(px) => px.max(1.0),
        }
    }
}

/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct VoiceOrbProps {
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
    pub renderer: Value<VoiceOrbRenderer>,
    /// Reduced motion.
    pub reduced_motion: Value<Option<bool>>,
    /// Label.
    pub label: Value<Option<String>>,
}

impl Default for VoiceOrbProps {
    fn default() -> Self {
        Self {
            state: Value::Fixed(VoiceOrbState::Idle),
            level: Value::Fixed(None),
            input_level: Value::Fixed(None),
            output_level: Value::Fixed(None),
            simulate: Value::Fixed(false),
            size: Value::Fixed(VoiceOrbSize::Lg),
            renderer: Value::Fixed(VoiceOrbRenderer::Auto),
            reduced_motion: Value::Fixed(None),
            label: Value::Fixed(None),
        }
    }
}

impl VoiceOrbProps {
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
    pub fn renderer<M>(mut self, value: impl IntoValue<VoiceOrbRenderer, M>) -> Self {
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
}

impl VoiceOrbState {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Connecting => "Connecting",
            Self::Listening => "Listening",
            Self::Thinking => "Thinking",
            Self::Speaking => "Speaking",
            Self::Interrupted => "Interrupted",
            Self::Muted => "Muted",
            Self::Error => "Error",
        }
    }
}

pub(crate) fn energy(p: &VoiceOrbProps) -> f32 {
    let side = match read(&p.state) {
        VoiceOrbState::Listening => read(&p.input_level),
        VoiceOrbState::Speaking => read(&p.output_level),
        _ => None,
    };
    unit(
        side.or_else(|| read(&p.level))
            .unwrap_or(if read(&p.simulate) { 0.45 } else { 0.0 }),
    )
}

fn schedule_phase(phase: Signal<f32>, timer: Rc<Cell<Option<TimerId>>>, start: u64) {
    let repeat = timer.clone();
    let next = clock::after(Duration::from_millis(33), move || {
        phase.set(clock::span(start, clock::current_nanos()));
        schedule_phase(phase, repeat.clone(), start);
    });
    timer.set(Some(next));
}

pub(crate) fn voice_phase(running: impl Fn() -> bool + Clone + 'static) -> Signal<f32> {
    let phase = Signal::new(0.0);
    let timer = Rc::new(Cell::new(None::<TimerId>));
    let cleanup = timer.clone();
    let switch = move |active| {
        if let Some(id) = timer.take() {
            clock::cancel(id);
        }
        if active {
            schedule_phase(phase, timer.clone(), clock::current_nanos());
        }
    };
    let initial = running.clone();
    let mount = switch.clone();
    gui::on_mounted(move || mount(gui::untracked(initial)));
    let _watch = gui::watch(running, move |active, _| switch(*active));
    gui::on_cleanup(move || {
        if let Some(id) = cleanup.take() {
            clock::cancel(id);
        }
    });
    phase
}

pub(crate) fn sphere(state: VoiceOrbState, level: f32, color: Color, lines: usize, cross: bool, phase: f32) -> Sketch {
    let mut marks = Vec::new();
    let flatten = if state == VoiceOrbState::Interrupted { 0.55 } else { 1.0 };
    let alpha = match state {
        VoiceOrbState::Muted | VoiceOrbState::Error => 0.37,
        _ => 0.88,
    };
    let turn = phase * std::f32::consts::TAU;
    let radius = match state {
        VoiceOrbState::Idle => 0.43 + 0.01 * (turn / 4.6).sin(),
        VoiceOrbState::Thinking => 0.34 + 0.015 * (turn / 1.8).sin(),
        VoiceOrbState::Speaking => 0.43 + 0.023 * level,
        _ => 0.44,
    };
    for row in 0..lines {
        let y = fraction(row.saturating_add(1), lines.saturating_add(1)) * 2.0 - 1.0;
        let half = (1.0 - y * y).sqrt() * radius;
        let drift = match state {
            VoiceOrbState::Listening => turn,
            VoiceOrbState::Speaking => -turn,
            _ => 0.0,
        };
        let mut pts = Vec::new();
        for col in 0..=40 {
            let x = (fraction(col, 40) * 2.0 - 1.0) * half;
            let gap = state == VoiceOrbState::Error && x.abs() < 0.035;
            let trace =
                state == VoiceOrbState::Connecting && (fraction(col, 40) + y * 0.3 - phase).rem_euclid(1.0) > 0.52;
            if gap || trace {
                if !pts.is_empty() {
                    marks.push(Mark::Line {
                        pts: std::mem::take(&mut pts),
                        color: color.opacity(alpha),
                        width: 1.0,
                        dash: None,
                    });
                }
                continue;
            }
            let wave = (x * 21.0 + y * 5.0 + drift).sin() * level * half * 0.28;
            let point = (0.5 + x, 0.5 + (y * radius + wave) * flatten);
            pts.push(point);
        }
        if cross && row % 2 == 0 {
            marks.push(Mark::Line {
                pts: pts.iter().map(|&(x, y)| (1.0 - y, x)).collect(),
                color: color.opacity(alpha * 0.22),
                width: 0.8,
                dash: None,
            });
        }
        marks.push(Mark::Line {
            pts,
            color: color.opacity(alpha),
            width: 1.0,
            dash: (state == VoiceOrbState::Muted).then_some((1.0, 3.0)),
        });
    }
    Sketch { marks, relative: true }
}

/// Draw the meter without introducing interactive elements.
pub fn voice_orb(p: VoiceOrbProps) -> Element {
    component(move || {
        let (a, b, label, animation) = (p.size.clone(), p.size.clone(), p.clone(), p.clone());
        let c = use_chatcn();
        let phase = voice_phase(move || orb_moves(&animation));
        div()
            .named("voice-orb")
            .position(Position::Relative)
            .width(move || read(&a).px())
            .height(move || read(&b).px())
            .role(Role::Image)
            .aria_label(move || read(&label.label).or_else(|| Some(format!("Voice: {}", read(&label.state).label()))))
            .child(sketch(move || {
                let t = if orb_moves(&p) { phase.get() } else { 0.0 };
                sphere(read(&p.state), animated_energy(&p, t), c.get().fg, 18, false, t)
            }))
    })
    .into_element()
}

pub(crate) fn orb_moves(p: &VoiceOrbProps) -> bool {
    !read(&p.reduced_motion).unwrap_or_else(gui::environment::reduced_motion)
        && !matches!(
            read(&p.state),
            VoiceOrbState::Interrupted | VoiceOrbState::Muted | VoiceOrbState::Error
        )
}

pub(crate) fn animated_energy(p: &VoiceOrbProps, phase: f32) -> f32 {
    let state = read(&p.state);
    if !matches!(
        state,
        VoiceOrbState::Listening | VoiceOrbState::Speaking | VoiceOrbState::Interrupted
    ) {
        return 0.0;
    }
    let supplied = read(&p.level).is_some()
        || match state {
            VoiceOrbState::Listening => read(&p.input_level).is_some(),
            VoiceOrbState::Speaking => read(&p.output_level).is_some(),
            _ => false,
        };
    let baseline = energy(p);
    if supplied || !read(&p.simulate) {
        baseline
    } else {
        unit(baseline + 0.22 * (phase * 10.0).sin() + 0.16 * (phase * 17.0).sin())
    }
}
