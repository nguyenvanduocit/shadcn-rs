//! Ray-march a lit solid into a live character grid.

use super::line_draw_reveal::pixel_count;
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::ascii_video::{glyph, text_grid};
use super::line_draw_reveal::{elapsed, pause, picture, size, unit, visible};
use crate::theme::use_chatcn;
use gui::{Bind, DragPhase, NamedKey, Signal, text_bound};

/// Shape for ray-marching.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum AsciiShape {
    /// Ring torus.
    #[default]
    Torus,
    /// Rounded cube.
    Cube,
    /// Octahedron.
    Octahedron,
    /// Closed polygon contours in a normalized view box.
    Extruded(Vec<Vec<(f32, f32)>>),
}
/// Idle rotation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AsciiMotion {
    /// Rotate on both axes, or sway when showing an extruded mark.
    #[default]
    Auto,
    /// Rotate on both axes.
    Tumble,
    /// Rotate horizontally.
    Turntable,
    /// Rock around the facing pose.
    Sway,
}
/// Orientation in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AsciiPose {
    /// Pitch.
    pub pitch: f32,
    /// Yaw.
    pub yaw: f32,
}
impl Default for AsciiPose {
    fn default() -> Self {
        Self { pitch: 18.0, yaw: 20.0 }
    }
}

fn polygon_distance(x: f32, y: f32, contours: &[Vec<(f32, f32)>]) -> f32 {
    let mut inside = false;
    let mut dist = 3.0_f32;
    for polygon in contours {
        for (&(ax, ay), &(bx, by)) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
            let (dx, dy) = (bx - ax, by - ay);
            let t = unit(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(0.00001));
            dist = dist.min((x - (ax + dx * t)).hypot(y - (ay + dy * t)));
            if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
                inside = !inside;
            }
        }
    }
    if inside { -dist } else { dist }
}
fn distance(p: &Ascii3dProps, [x, y, z]: [f32; 3]) -> f32 {
    match &p.shape {
        AsciiShape::Torus => (x.hypot(z) - 0.57).hypot(y) - 0.24,
        AsciiShape::Cube => {
            let q = [x.abs() - 0.56, y.abs() - 0.56, z.abs() - 0.56];
            let [a, b, c] = q;
            a.max(0.0).hypot(b.max(0.0)).hypot(c.max(0.0)) + a.max(b).max(c).min(0.0) - 0.045
        }
        AsciiShape::Octahedron => (x.abs() + y.abs() + z.abs() - 0.95) * 0.577_350_26,
        AsciiShape::Extruded(path) => {
            let a = polygon_distance(x * 0.5 + 0.5, 0.5 - y * 0.5, path) * 2.0;
            let b = z.abs() - size(p.depth, 0.4) * 0.5;
            a.max(0.0).hypot(b.max(0.0)) + a.max(b).min(0.0)
        }
    }
}
fn render_ascii(p: &Ascii3dProps, pose: AsciiPose, cols: u16, rows: u16) -> String {
    let ramp = p.ramp.chars().collect::<Vec<_>>();
    let (a, b) = pose.pitch.to_radians().sin_cos();
    let (c, d) = pose.yaw.to_radians().sin_cos();
    let rotate = |[x, y, z]: [f32; 3]| {
        let x1 = d.mul_add(x, -c * z);
        let z1 = c.mul_add(x, d * z);
        [x1, b.mul_add(y, -a * z1), a.mul_add(y, b * z1)]
    };
    let sdf = |point| distance(p, rotate(point));
    let zoom = size(p.zoom, 1.0);
    let aspect = size(p.aspect_ratio, 1.0);
    text_grid(cols, rows, |x, y| {
        let x = (f32::from(x) / f32::from(cols) - 0.5) * 2.35 * aspect / zoom;
        let y = (0.5 - f32::from(y) / f32::from(rows)) * 2.35 / zoom;
        let mut z = -2.2;
        for _ in 0..48 {
            let dist = sdf([x, y, z]);
            if dist < 0.012 {
                let e = 0.013;
                let dx = sdf([x + e, y, z]) - sdf([x - e, y, z]);
                let dy = sdf([x, y + e, z]) - sdf([x, y - e, z]);
                let dz = sdf([x, y, z + e]) - sdf([x, y, z - e]);
                let normal = dx.hypot(dy).hypot(dz).max(0.00001);
                let shade = 0.17 + 0.83 * unit((-dx * 0.45 + dy * 0.55 - dz * 0.71) / normal);
                return glyph(&ramp, shade);
            }
            z += dist.max(0.003);
            if z > 2.2 {
                break;
            }
        }
        ' '
    })
}

/// Inputs to [ascii_3d].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct Ascii3dProps {
    /// shape.
    pub shape: AsciiShape,
    /// label.
    pub label: Option<String>,
    /// columns.
    pub columns: u16,
    /// aspect ratio.
    pub aspect_ratio: f32,
    /// motion.
    pub motion: AsciiMotion,
    /// speed.
    pub speed: f32,
    /// zoom.
    pub zoom: f32,
    /// depth.
    pub depth: f32,
    /// ramp.
    pub ramp: String,
    /// fps.
    pub fps: u8,
    /// interactive.
    pub interactive: bool,
    /// still.
    pub still: AsciiPose,
    /// paused.
    pub paused: Bind<bool>,
    /// pause control.
    pub pause_control: bool,
    /// width.
    pub width: f32,
    /// visible.
    pub visible: bool,
}

impl Default for Ascii3dProps {
    fn default() -> Self {
        Self {
            shape: Default::default(),
            label: Default::default(),
            columns: 64,
            aspect_ratio: 1.0,
            motion: Default::default(),
            speed: 1.0,
            zoom: 1.0,
            depth: 0.4,
            ramp: ".,-~:;=!*#$@".into(),
            fps: 20,
            interactive: true,
            still: Default::default(),
            paused: Default::default(),
            pause_control: true,
            width: 350.0,
            visible: true,
        }
    }
}

impl Ascii3dProps {
    /// Set shape.
    #[must_use]
    pub fn shape(mut self, value: AsciiShape) -> Self {
        self.shape = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: Option<String>) -> Self {
        self.label = value;
        self
    }

    /// Set columns.
    #[must_use]
    pub fn columns(mut self, value: u16) -> Self {
        self.columns = value;
        self
    }

    /// Set aspect ratio.
    #[must_use]
    pub fn aspect_ratio(mut self, value: f32) -> Self {
        self.aspect_ratio = value;
        self
    }

    /// Set motion.
    #[must_use]
    pub fn motion(mut self, value: AsciiMotion) -> Self {
        self.motion = value;
        self
    }

    /// Set speed.
    #[must_use]
    pub fn speed(mut self, value: f32) -> Self {
        self.speed = value;
        self
    }

    /// Set zoom.
    #[must_use]
    pub fn zoom(mut self, value: f32) -> Self {
        self.zoom = value;
        self
    }

    /// Set depth.
    #[must_use]
    pub fn depth(mut self, value: f32) -> Self {
        self.depth = value;
        self
    }

    /// Set ramp.
    #[must_use]
    pub fn ramp(mut self, value: String) -> Self {
        self.ramp = value;
        self
    }

    /// Set fps.
    #[must_use]
    pub fn fps(mut self, value: u8) -> Self {
        self.fps = value;
        self
    }

    /// Set interactive.
    #[must_use]
    pub fn interactive(mut self, value: bool) -> Self {
        self.interactive = value;
        self
    }

    /// Set still.
    #[must_use]
    pub fn still(mut self, value: AsciiPose) -> Self {
        self.still = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: Bind<bool>) -> Self {
        self.paused = value;
        self
    }

    /// Set pause control.
    #[must_use]
    pub fn pause_control(mut self, value: bool) -> Self {
        self.pause_control = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set visible.
    #[must_use]
    pub fn visible(mut self, value: bool) -> Self {
        self.visible = value;
        self
    }
}

/// Ray-march a lit solid into a live character grid.
pub fn ascii_3d<M>(props: impl IntoValue<Ascii3dProps, M>) -> Element {
    let props: Value<Ascii3dProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let dragging = Signal::new(None::<(f32, f32, AsciiPose)>);
        let offset = Signal::new(AsciiPose { yaw: 0.0, pitch: 0.0 });
        let loops = move || data.with(|p| p.speed.is_finite() && p.speed.abs() > 0.0) && !crate::motion::reduced();
        let time = elapsed(
            move || {
                loops()
                    && data.with(|p| p.visible)
                    && visible()
                    && !paused.get().unwrap_or(false)
                    && dragging.with(Option::is_none)
            },
            32,
        );
        let tick = Computed::new(move || {
            let fps = f32::from(data.with(|p| p.fps.clamp(1, 30)));
            (time() * fps).floor() / fps
        });
        let w = move || size(data.with(|p| p.width), 350.0);
        let h = move || w() / size(data.with(|p| p.aspect_ratio), 1.0);
        let cols = move || data.with(|p| p.columns.clamp(8, 160));
        let font = move || w() / f32::from(cols()) / 0.6;
        let rendered = Computed::new(move || {
            data.with(|p| {
                let mut pose = p.still;
                let interactive = offset.get();
                let elapsed = tick.get() * if p.speed.is_finite() { p.speed } else { 0.0 };
                pose.pitch += interactive.pitch;
                pose.yaw += interactive.yaw;
                if loops() {
                    match p.motion {
                        AsciiMotion::Auto if matches!(p.shape, AsciiShape::Extruded(_)) => {
                            pose.yaw += (elapsed * 0.84).sin() * 25.0
                        }
                        AsciiMotion::Tumble | AsciiMotion::Auto => {
                            pose.yaw += elapsed * 28.0;
                            pose.pitch += elapsed * 14.0;
                        }
                        AsciiMotion::Turntable => pose.yaw += elapsed * 28.0,
                        AsciiMotion::Sway => pose.yaw += (elapsed * 0.84).sin() * 25.0,
                    }
                }
                let rows = u16::try_from(pixel_count(h() / font())).unwrap_or(64).clamp(4, 160);
                render_ascii(p, pose, cols(), rows)
            })
        });
        let interactive = move || data.with(|p| p.interactive);
        picture("ascii-3d", move || {
            data.with(|p| {
                p.label.clone().unwrap_or_else(|| {
                    match p.shape {
                        AsciiShape::Torus => "A torus drawn in ASCII",
                        AsciiShape::Cube => "A cube drawn in ASCII",
                        AsciiShape::Octahedron => "An octahedron drawn in ASCII",
                        AsciiShape::Extruded(_) => "An extruded mark drawn in ASCII",
                    }
                    .into()
                })
            })
        })
        .width(w)
        .height(h)
        .focusable()
        .tab_stop(interactive)
        .aria_description(move || {
            if interactive() {
                "Drag or use the arrow keys to rotate.".into()
            } else {
                String::new()
            }
        })
        .on_key_down(move |ev| {
            if !gui::untrack(interactive) {
                return false;
            }
            let (pitch, yaw) = if ev.is(NamedKey::ArrowLeft) {
                (0.0, -15.0)
            } else if ev.is(NamedKey::ArrowRight) {
                (0.0, 15.0)
            } else if ev.is(NamedKey::ArrowUp) {
                (-15.0, 0.0)
            } else if ev.is(NamedKey::ArrowDown) {
                (15.0, 0.0)
            } else {
                return false;
            };
            offset.update(|p| {
                p.pitch = (p.pitch + pitch).rem_euclid(360.0);
                p.yaw = (p.yaw + yaw).rem_euclid(360.0);
            });
            true
        })
        .on_drag(move |ev| {
            if !gui::untrack(interactive) {
                return;
            }
            match ev.phase {
                DragPhase::Start => dragging.set(Some((ev.x, ev.y, offset.get_untracked()))),
                DragPhase::Move => {
                    if let Some((x, y, from)) = dragging.get_untracked() {
                        if (ev.x - x).hypot(ev.y - y) > primitives::carousel::CLICK_SLOP {
                            gui::interact::claim_press();
                            offset.set(AsciiPose {
                                pitch: from.pitch + (ev.y - y) * 0.55,
                                yaw: from.yaw + (ev.x - x) * 0.55,
                            });
                        }
                    }
                }
                DragPhase::End | DragPhase::Cancel => dragging.set(None),
            }
        })
        .child(
            text_bound(move || rendered.get())
                .named("ascii-3d-glyphs")
                .aria_hidden(true)
                .font_family(move || c.mono())
                .text_size(font)
                .line_height(move || LineHeight::Px(font()))
                .text_color(move || c.get().fg),
        )
        .child(pause("ascii-3d-pause", paused, move || {
            loops() && data.with(|p| p.pause_control)
        }))
    })
    .into_element()
}
