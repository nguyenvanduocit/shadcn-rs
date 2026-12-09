//! Project graticules, geographic markers, and great-circle routes.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{elapsed, pause, picture, size, visible};
use crate::data::parts::{canvas, stroke};
use crate::theme::use_chatcn;
use gui::{Bind, Color, Figure, PathBuilder};

/// How to draw the graticule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlobeVariant {
    /// Latitude and longitude lines.
    #[default]
    Lines,
    /// A regular dot lattice.
    Dots,
}
/// Treatment of the hidden hemisphere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlobeBackface {
    /// Show dim lines through the globe.
    #[default]
    Faint,
    /// Draw only the near side.
    Hidden,
}
/// A geographic marker.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlobeMarker {
    /// Stable marker id.
    pub id: String,
    /// Latitude in degrees.
    pub lat: f32,
    /// Longitude in degrees.
    pub lon: f32,
    /// Accessible location name.
    pub label: Option<String>,
    /// Filled marker.
    pub active: bool,
}
fn sphere(lat: f32, lon: f32) -> [f32; 3] {
    let (a, b) = lat.to_radians().sin_cos();
    let (c, d) = lon.to_radians().sin_cos();
    [b * c, a, b * d]
}
fn project([x, y, z]: [f32; 3], lon: f32, tilt: f32, r: f32) -> (f32, f32, f32) {
    let (s, c) = lon.to_radians().sin_cos();
    let (u, v) = tilt.to_radians().sin_cos();
    let x1 = c.mul_add(x, -s * z);
    let z1 = s.mul_add(x, c * z);
    let y1 = v.mul_add(y, -u * z1);
    let z2 = u.mul_add(y, v * z1);
    (r + x1 * r * 0.89, r - y1 * r * 0.89, z2)
}
fn arc(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let [ax, ay, az] = a;
    let [bx, by, bz] = b;
    let dot = (ax * bx + ay * by + az * bz).clamp(-1.0, 1.0);
    let theta = dot.acos();
    let sin = theta.sin();
    if sin.abs() < 0.0001 {
        if dot < 0.0 {
            let (x, y, z) = if ax.abs() < 0.82 {
                (0.0, az, -ay)
            } else {
                (-az, 0.0, ax)
            };
            let length = x.hypot(y).hypot(z).max(0.0001);
            let (v, u) = (std::f32::consts::PI * t).sin_cos();
            return [
                ax * u + x / length * v,
                ay * u + y / length * v,
                az * u + z / length * v,
            ];
        }
        return a;
    }
    let a = ((1.0 - t) * theta).sin() / sin;
    let b = (t * theta).sin() / sin;
    let lift = 1.0 + (t * std::f32::consts::PI).sin() * 0.12;
    [
        (ax * a + bx * b) * lift,
        (ay * a + by * b) * lift,
        (az * a + bz * b) * lift,
    ]
}
fn globe(p: &WireframeGlobeProps, n: f32, turned: f32, ink: Color, accent: Color) -> Vec<Figure> {
    let center = n * 0.5;
    let project = |point| {
        project(
            point,
            if turned.is_finite() { turned } else { 0.0 },
            if p.tilt.is_finite() { p.tilt } else { 0.0 },
            center,
        )
    };
    let step = usize::from(p.grid_step.clamp(3, 90));
    let mut out = vec![stroke(
        PathBuilder::circle(center, center, center * 0.89),
        ink.opacity(0.6),
        1.0,
        None,
    )];
    let mut line = |points: Vec<[f32; 3]>, color: Color, width: f32| {
        let mut front = PathBuilder::default();
        let mut back = PathBuilder::default();
        for pair in points.windows(2) {
            if let [a, b] = pair {
                let (x1, y1, z1) = project(*a);
                let (x2, y2, z2) = project(*b);
                if z1 + z2 >= 0.0 {
                    front = std::mem::take(&mut front).move_to(x1, y1).line_to(x2, y2);
                } else if p.backface == GlobeBackface::Faint {
                    back = std::mem::take(&mut back).move_to(x1, y1).line_to(x2, y2);
                }
            }
        }
        out.push(stroke(back, color.opacity(0.16), width, None));
        out.push(stroke(front, color, width, None));
    };
    if p.variant == GlobeVariant::Lines {
        for lat in (-90_i16..=90).step_by(step) {
            line(
                (-180_i16..=180)
                    .step_by(4)
                    .map(|lon| sphere(f32::from(lat), f32::from(lon)))
                    .collect(),
                ink,
                0.8,
            );
        }
        for lon in (-180_i16..180).step_by(step) {
            line(
                (-90_i16..=90)
                    .step_by(3)
                    .map(|lat| sphere(f32::from(lat), f32::from(lon)))
                    .collect(),
                ink,
                0.8,
            );
        }
    }
    for (a, b) in &p.routes {
        if let (Some(a), Some(b)) = (
            p.markers.iter().find(|m| m.id == *a),
            p.markers.iter().find(|m| m.id == *b),
        ) {
            let (a, b) = (sphere(a.lat, a.lon), sphere(b.lat, b.lon));
            line(
                (0_u8..=40).map(|i| arc(a, b, f32::from(i) / 40.0)).collect(),
                accent,
                1.7,
            );
        }
    }
    if p.variant == GlobeVariant::Dots {
        for lat in (-90_i16..=90).step_by(step) {
            for lon in (-180_i16..180).step_by(step) {
                let (x, y, z) = project(sphere(f32::from(lat), f32::from(lon)));
                if z >= 0.0 || p.backface == GlobeBackface::Faint {
                    out.push(PathBuilder::circle(x, y, 1.3).fill(ink.opacity(if z >= 0.0 { 0.8 } else { 0.16 })));
                }
            }
        }
    }
    for m in &p.markers {
        let (x, y, z) = project(sphere(m.lat, m.lon));
        if z >= 0.0 {
            let shape = PathBuilder::rect(x - 2.8, y - 2.8, 5.6, 5.6);
            out.push(if m.active {
                shape.fill(accent)
            } else {
                stroke(shape, accent, 1.2, None)
            });
        }
    }
    out
}

/// Inputs to [wireframe_globe].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct WireframeGlobeProps {
    /// variant.
    pub variant: GlobeVariant,
    /// grid step.
    pub grid_step: u16,
    /// markers.
    pub markers: Vec<GlobeMarker>,
    /// routes.
    pub routes: Vec<(String, String)>,
    /// speed.
    pub speed: f32,
    /// tilt.
    pub tilt: f32,
    /// longitude.
    pub longitude: f32,
    /// backface.
    pub backface: GlobeBackface,
    /// label.
    pub label: String,
    /// visible.
    pub visible: bool,
    /// size.
    pub size: f32,
    /// paused.
    pub paused: Bind<bool>,
}

impl Default for WireframeGlobeProps {
    fn default() -> Self {
        Self {
            variant: Default::default(),
            grid_step: 15,
            markers: Default::default(),
            routes: Default::default(),
            speed: 6.0,
            tilt: 18.0,
            longitude: 10.0,
            backface: Default::default(),
            label: "Wireframe globe".into(),
            visible: true,
            size: 230.0,
            paused: Default::default(),
        }
    }
}

impl WireframeGlobeProps {
    /// Set variant.
    #[must_use]
    pub fn variant(mut self, value: GlobeVariant) -> Self {
        self.variant = value;
        self
    }

    /// Set grid step.
    #[must_use]
    pub fn grid_step(mut self, value: u16) -> Self {
        self.grid_step = value;
        self
    }

    /// Set markers.
    #[must_use]
    pub fn markers(mut self, value: Vec<GlobeMarker>) -> Self {
        self.markers = value;
        self
    }

    /// Set routes.
    #[must_use]
    pub fn routes(mut self, value: Vec<(String, String)>) -> Self {
        self.routes = value;
        self
    }

    /// Set speed.
    #[must_use]
    pub fn speed(mut self, value: f32) -> Self {
        self.speed = value;
        self
    }

    /// Set tilt.
    #[must_use]
    pub fn tilt(mut self, value: f32) -> Self {
        self.tilt = value;
        self
    }

    /// Set longitude.
    #[must_use]
    pub fn longitude(mut self, value: f32) -> Self {
        self.longitude = value;
        self
    }

    /// Set backface.
    #[must_use]
    pub fn backface(mut self, value: GlobeBackface) -> Self {
        self.backface = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set visible.
    #[must_use]
    pub fn visible(mut self, value: bool) -> Self {
        self.visible = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: f32) -> Self {
        self.size = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: Bind<bool>) -> Self {
        self.paused = value;
        self
    }
}

/// Project graticules, geographic markers, and great-circle routes.
pub fn wireframe_globe<M>(props: impl IntoValue<WireframeGlobeProps, M>) -> Element {
    let props: Value<WireframeGlobeProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let spins = move || data.with(|p| p.speed.is_finite() && p.speed.abs() > 0.0) && !crate::motion::reduced();
        let seconds = elapsed(
            move || spins() && data.with(|p| p.visible) && visible() && !paused.get().unwrap_or(false),
            50,
        );
        let n = move || size(data.with(|p| p.size), 230.0);
        picture("wireframe-globe", move || {
            data.with(|p| {
                if p.label.is_empty() {
                    return String::new();
                }
                let labels = p
                    .markers
                    .iter()
                    .filter_map(|m| m.label.as_deref())
                    .collect::<Vec<_>>()
                    .join(", ");
                if labels.is_empty() {
                    p.label.clone()
                } else {
                    format!("{} · {labels}", p.label)
                }
            })
        })
        .width(n)
        .height(n)
        .child(
            canvas(move || {
                data.with(|p| {
                    let tokens = c.get();
                    let angle = if spins() {
                        (p.speed * seconds() + p.longitude).rem_euclid(360.0)
                    } else {
                        p.longitude
                    };
                    globe(p, n(), angle, tokens.fg_muted, tokens.accent)
                })
            })
            .width(n)
            .height(n)
            .aria_hidden(true),
        )
        .child(pause("wireframe-globe-pause", paused, spins))
    })
    .into_element()
}
