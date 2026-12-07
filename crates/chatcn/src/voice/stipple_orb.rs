//! Stipple orb.

use super::voice_orb::{VoiceOrbRenderer, VoiceOrbSize, VoiceOrbState};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};

use super::dither_orb::{DitherAlgorithm, DitherForm, DitherTones};
use super::voice_orb::{VoiceOrbProps, animated_energy, orb_moves, sphere};
use crate::observability::parts::{Mark, Sketch, sketch};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Bounds, Color, Computed, Role, Signal, div, text_bound};

#[derive(Clone, PartialEq)]
pub(super) enum OrbPaint {
    Stipple {
        dots: Option<u32>,
        bands: Vec<f32>,
    },
    Particle {
        density: f32,
    },
    Pixel {
        cells: Option<u16>,
        radius: f32,
        gap: f32,
    },
    Wireframe,
    Dither {
        pixel: Option<f32>,
        form: DitherForm,
        tones: DitherTones,
        algorithm: DitherAlgorithm,
    },
    Halftone {
        rows: Option<u16>,
    },
    Ascii {
        columns: Option<u16>,
        ramp: String,
    },
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "viewport intersection and orb geometry operate on logical floats"
)]
pub(super) fn paint_orb(
    name: &'static str,
    props: VoiceOrbProps,
    paused: gui::Bind<bool>,
    ink: Computed<Option<Color>>,
    pause_control: Computed<Option<bool>>,
    paint: impl Fn() -> OrbPaint + 'static,
) -> gui::Div {
    let paused = gui::once::use_model(paused);
    let style = Computed::new(paint);
    let theme = use_chatcn();
    let bounds = Signal::new(None::<Bounds>);
    let w = super::parts::live(&props.size);
    let h = w.clone();
    let size = w.clone();
    let size_for_control = size.clone();
    let model = props.clone();
    let reduced = super::parts::live(&props.reduced_motion);
    let state = super::parts::live(&props.state);
    let label = super::parts::live(&props.label);
    let running = move || {
        let visible = bounds.get().is_none_or(|b| {
            gui::environment::window_size()
                .is_none_or(|(w, h)| b.x < w && b.y < h && b.x + b.width > 0.0 && b.y + b.height > 0.0)
        });
        visible && gui::environment::window_visible() && !paused.get().unwrap_or_default() && orb_moves(&model)
    };
    let phase = paused_phase(running);
    let look = move || {
        let t = if reduced().unwrap_or_else(gui::environment::reduced_motion) {
            0.0
        } else {
            phase()
        };
        (
            crate::read(&props.state),
            animated_energy(&props, t),
            t,
            ink.get().unwrap_or_else(|| theme.get().fg),
        )
    };
    let draw = look.clone();
    let ascii = look;
    let caption = move || style.with(|paint| matches!(paint, OrbPaint::Ascii { .. }));
    let pause_name = match name {
        "stipple-orb" => "stipple-orb-pause",
        "particle-orb" => "particle-orb-pause",
        "pixel-orb" => "pixel-orb-pause",
        "wireframe-orb" => "wireframe-orb-pause",
        "dither-orb" => "dither-orb-pause",
        "halftone-orb" => "halftone-orb-pause",
        _ => "ascii-orb-pause",
    };
    div()
        .named(name)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .child(
            div()
                .role(Role::Image)
                .aria_label(move || label().or_else(|| Some(format!("Voice: {}", state().label()))))
                .width(move || w().px())
                .height(move || h().px())
                .on_measured(move |b| {
                    if bounds.get_untracked() != Some(*b) {
                        bounds.set(Some(*b));
                    }
                })
                .child(show(
                    move || !caption(),
                    move || {
                        let draw = draw.clone();
                        let size = size.clone();
                        sketch(move || {
                            let (state, level, t, color) = draw();
                            style.with(|style| picture(style, size().px(), state, level, t, color))
                        })
                        .width(pct(100.0))
                        .height(pct(100.0))
                        .aria_hidden(true)
                    },
                ))
                .child(show(caption, {
                    let size = size_for_control.clone();
                    move || {
                        let size = size.clone();
                        let ascii = ascii.clone();
                        text_bound(move || {
                            let (state, level, t, _) = ascii();
                            style.with(|paint| match paint {
                                OrbPaint::Ascii { columns, ramp } => {
                                    glyphs(*columns, ramp, size().px(), state, level, t)
                                }
                                _ => String::new(),
                            })
                        })
                        .aria_hidden(true)
                        .font_family(move || theme.mono())
                        .text_size(9.0)
                        .line_height(9.0)
                        .text_color(move || ink.get().unwrap_or_else(|| theme.get().fg))
                    }
                })),
        )
        .child(show(
            move || pause_control.get().unwrap_or_else(|| size_for_control().px() >= 120.0),
            move || {
                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                    .named(pause_name)
                    .aria_checked(move || super::voice_controls::toggle(paused.get().unwrap_or_default()))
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
}

fn paused_phase(running: impl Fn() -> bool + Copy + 'static) -> impl Fn() -> f32 + Copy {
    let now = gui::clock::current_time();
    let start = Signal::new(gui::untrack(running).then_some(now));
    let elapsed = Signal::new(std::time::Duration::ZERO);
    let ticks = crate::agents::parts::use_now(std::time::Duration::from_millis(33), running);
    let _advance = gui::watch(running, move |active, _| {
        let now = gui::clock::current_time();
        if *active {
            start.set(Some(now));
        } else if let Some(then) = start.get_untracked() {
            elapsed.set(elapsed.get_untracked().saturating_add(now.saturating_sub(then)));
            start.set(None);
        }
    });
    move || {
        elapsed
            .get()
            .saturating_add(
                start
                    .get()
                    .map_or(std::time::Duration::ZERO, |then| ticks.get().saturating_sub(then)),
            )
            .as_secs_f32()
    }
}

fn bounded(value: f32, min: u16, max: u16) -> u16 {
    if !value.is_finite() {
        return min;
    }
    format!("{:.0}", value.clamp(f32::from(min), f32::from(max)))
        .parse::<u16>()
        .unwrap_or(min)
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "orb deformation and lighting are bounded floating-point geometry"
)]
fn light(x: f32, y: f32, state: VoiceOrbState, level: f32, t: f32, form: DitherForm) -> Option<f32> {
    let reach = 0.77 + level * 0.17;
    let x = x / reach;
    let y = y / reach;
    let distance = x.hypot(y);
    let height = match form {
        DitherForm::Sphere if distance < 1.0 => (1.0 - distance * distance).sqrt(),
        DitherForm::Torus if (distance - 0.65).abs() < 0.31 => (1.0 - ((distance - 0.65) / 0.31).powi(2)).sqrt(),
        DitherForm::Capsule => {
            let r = x.hypot((y.abs() - 0.36).max(0.0));
            if r >= 0.68 {
                return None;
            }
            (1.0 - (r / 0.68).powi(2)).sqrt()
        }
        DitherForm::Cube if x.abs().max(y.abs()) < 0.76 => (1.0 - (x.abs() + y.abs()) * 0.52).max(0.0),
        _ => return None,
    };
    let direction = if state == VoiceOrbState::Listening { 1.0 } else { -1.0 };
    let wave = (distance * 19.0 + t * 5.0 * direction).sin();
    let shape = (height * 0.54 - x * 0.21 - y * 0.22 + 0.24 + wave * level * 0.17).clamp(0.0, 1.0);
    Some(match state {
        VoiceOrbState::Muted => shape * 0.35,
        VoiceOrbState::Interrupted => shape * 0.66,
        VoiceOrbState::Error => {
            if y.abs() < 0.18 {
                shape
            } else {
                shape * 0.25
            }
        }
        VoiceOrbState::Thinking => shape * (0.65 + 0.21 * (t * 2.1 + x * 7.0).cos()),
        VoiceOrbState::Connecting => shape * (0.56 + 0.35 * (distance * 14.0 - t * 3.0).sin()),
        _ => shape,
    })
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "ordered dither indices are bounded and geometric ratios use positive dimensions"
)]
fn picture(paint: &OrbPaint, px: f32, state: VoiceOrbState, level: f32, t: f32, color: Color) -> Sketch {
    if matches!(paint, OrbPaint::Wireframe) {
        return sphere(state, level, color, 16, true, t);
    }
    if let OrbPaint::Stipple { dots, bands } = paint {
        let default = u32::from(bounded(px * px / 15.0, 35, 3200));
        let dots = u16::try_from(dots.unwrap_or(default).clamp(1, 3200)).unwrap_or(3200);
        let scale = (0.37 + level * 0.07).clamp(0.0, 0.46);
        let force = (level + bands.iter().take(8).copied().map(super::waveform::unit).sum::<f32>() / 8.0).min(1.0);
        let marks = (0..dots)
            .map(|index| {
                let share = (f32::from(index) + 0.5) / f32::from(dots);
                let radius = share.sqrt() * scale;
                let angle = f32::from(index) * 2.399_963_1 + t * 0.15;
                let x = angle.cos() * radius;
                let y = angle.sin() * radius;
                let opacity = light(x * 2.0, y * 2.0, state, force, t, DitherForm::Sphere).unwrap_or(0.12);
                Mark::Dot {
                    at: (0.5 + x, 0.5 + y),
                    r: (px / f32::from(dots).sqrt() * 0.24).max(0.45),
                    color: color.opacity(opacity),
                }
            })
            .collect();
        return Sketch { marks, relative: true };
    }
    let columns = match paint {
        OrbPaint::Stipple { dots, .. } => {
            let count = dots.unwrap_or(u32::from(bounded(px * px / 15.0, 35, 3200)));
            bounded(
                f32::from(u16::try_from(count.min(3200)).unwrap_or(3200)).sqrt() * 1.12,
                5,
                64,
            )
        }
        OrbPaint::Particle { density } => bounded(px.sqrt() * 3.6 * density.max(0.0).sqrt(), 5, 56),
        OrbPaint::Pixel { cells, .. } => cells.unwrap_or_else(|| bounded(px / 9.0, 7, 29)).clamp(1, 64),
        OrbPaint::Halftone { rows } => rows.unwrap_or_else(|| bounded(px / 7.0, 4, 36)).clamp(1, 64),
        OrbPaint::Dither { pixel, .. } => bounded(
            px / pixel.unwrap_or(if px <= 72.0 { 1.0 } else { 2.0 }).max(0.5),
            5,
            160,
        ),
        OrbPaint::Ascii { .. } | OrbPaint::Wireframe => 1,
    };
    let step = 1.0 / f32::from(columns);
    let mut marks = Vec::new();
    let form = match paint {
        OrbPaint::Dither { form, .. } => *form,
        _ => DitherForm::Sphere,
    };
    for row in 0..columns {
        for col in 0..columns {
            let jitter = f32::from(row.wrapping_mul(37).wrapping_add(col.wrapping_mul(79)) % 97) / 97.0;
            let (mut cx, mut cy) = ((f32::from(col) + 0.5) * step, (f32::from(row) + 0.5) * step);
            if matches!(paint, OrbPaint::Stipple { .. } | OrbPaint::Particle { .. }) {
                cx += (jitter - 0.5) * step * 0.7;
                cy += ((jitter * 6.37).fract() - 0.5) * step * 0.7;
            }
            let force = match paint {
                OrbPaint::Stipple { bands, .. } => {
                    (level + bands.iter().take(8).copied().map(super::waveform::unit).sum::<f32>() / 8.0).min(1.0)
                }
                _ => level,
            };
            let Some(n) = light(cx * 2.0 - 1.0, cy * 2.0 - 1.0, state, force, t, form) else {
                continue;
            };
            match paint {
                OrbPaint::Pixel { radius, gap, .. } => {
                    let h = step * (1.0 - super::waveform::unit(*gap)) * 0.5;
                    let r = h * super::waveform::unit(*radius);
                    marks.push(Mark::Fill {
                        color: color.opacity(n),
                        pts: vec![
                            (cx - h + r, cy - h),
                            (cx + h - r, cy - h),
                            (cx + h, cy - h + r),
                            (cx + h, cy + h - r),
                            (cx + h - r, cy + h),
                            (cx - h + r, cy + h),
                            (cx - h, cy + h - r),
                            (cx - h, cy - h + r),
                        ],
                    });
                }
                OrbPaint::Dither { tones, algorithm, .. } => {
                    let (size, divisor): (u16, u16) = match algorithm {
                        DitherAlgorithm::Bayer4 => (4, 16),
                        DitherAlgorithm::Bayer8 => (8, 64),
                        DitherAlgorithm::BlueNoise => (1, 1),
                    };
                    let mut rank = 0_u16;
                    if size > 1 {
                        let mut bit = 1_u16;
                        while bit < size {
                            let x = (col & bit) / bit;
                            let y = (row & bit) / bit;
                            rank = rank * 4 + (x ^ y) * 2 + y;
                            bit *= 2;
                        }
                    }
                    let cut = if size == 1 {
                        jitter
                    } else {
                        (f32::from(rank) + 0.5) / f32::from(divisor)
                    };
                    let steps = match tones {
                        DitherTones::Two => 1.0,
                        DitherTones::Three => 2.0,
                        DitherTones::Four => 3.0,
                    };
                    let amount = (n * steps + 1.0 - cut).floor().min(steps) / steps;
                    if amount > 0.0 {
                        let h = step * 0.5;
                        marks.push(Mark::Fill {
                            color: color.opacity(amount),
                            pts: vec![(cx - h, cy - h), (cx + h, cy - h), (cx + h, cy + h), (cx - h, cy + h)],
                        });
                    }
                }
                OrbPaint::Halftone { .. } => marks.push(Mark::Dot {
                    at: (cx, cy),
                    r: (n.sqrt() * step * px * 0.45).max(0.45),
                    color,
                }),
                OrbPaint::Stipple { .. } => marks.push(Mark::Dot {
                    at: (cx, cy),
                    r: (step * px * 0.21).max(0.45),
                    color: color.opacity(n),
                }),
                OrbPaint::Particle { .. } => marks.push(Mark::Dot {
                    at: (cx, cy),
                    r: (step * px * (0.12 + 0.2 * jitter)).max(0.35),
                    color: color.opacity(n),
                }),
                _ => {}
            }
        }
    }
    Sketch { marks, relative: true }
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "ASCII raster samples a bounded grid and ramp"
)]
fn glyphs(columns: Option<u16>, ramp: &str, px: f32, state: VoiceOrbState, level: f32, t: f32) -> String {
    let columns = columns.unwrap_or_else(|| bounded(px / 5.4, 5, 64)).clamp(1, 96);
    let rows = ((columns.saturating_mul(3)) / 5).max(1);
    let chars = ramp.chars().take(256).collect::<Vec<_>>();
    let last = u16::try_from(chars.len().saturating_sub(1)).unwrap_or(255);
    let mut output = String::new();
    for y in 0..rows {
        for x in 0..columns {
            let a = (f32::from(x) + 0.5) * 2.0 / f32::from(columns) - 1.0;
            let b = (f32::from(y) + 0.5) * 2.0 / f32::from(rows) - 1.0;
            let ch = light(a, b, state, level, t, DitherForm::Sphere)
                .and_then(|n| chars.get(usize::from(bounded(n * f32::from(last), 0, last))).copied())
                .unwrap_or(' ');
            output.push(ch);
        }
        if y.saturating_add(1) < rows {
            output.push('\n');
        }
    }
    output
}

/// Inputs and callbacks for stipple orb.
#[derive(Clone)]
#[non_exhaustive]
pub struct StippleOrbProps {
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
    dots: Value<Option<u32>>,
    bands: Value<Vec<f32>>,
}

impl Default for StippleOrbProps {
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
            dots: Value::Fixed(None),
            bands: Value::Fixed(Vec::new()),
        }
    }
}

impl StippleOrbProps {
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

    /// Sets dots.
    #[must_use]
    pub fn dots<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.dots = value.into_value();
        self
    }

    /// Sets bands.
    #[must_use]
    pub fn bands<M>(mut self, value: impl IntoValue<Vec<f32>, M>) -> Self {
        self.bands = value.into_value();
        self
    }
}

/// Mounts stipple orb.
#[must_use]
pub fn stipple_orb(props: StippleOrbProps) -> Element {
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
        let dots = gui::Computed::new(super::parts::live(&props.dots));
        let bands = gui::Computed::new(super::parts::live(&props.bands));
        let p = super::voice_orb::VoiceOrbProps::default()
            .state(move || state.get())
            .size(move || size.get())
            .level(move || level.get())
            .input_level(move || input_level.get())
            .output_level(move || output_level.get())
            .simulate(move || simulate.get())
            .reduced_motion(move || reduced_motion.get())
            .label(move || label.get());
        paint_orb("stipple-orb", p, paused, ink, pause_control, move || {
            OrbPaint::Stipple {
                dots: dots.get(),
                bands: bands.get(),
            }
        })
    })
    .into_element()
}
