//! A bounded visual tilt with a scroll-linked or explicitly supplied progress.
use super::plain_screen::*;
use crate::read;
use gui::component::once::component;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, div};
/// Source of the visual progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeviceTiltMode {
    /// Settle as the frame approaches the center.
    #[default]
    Scroll,
    /// Hold the start pose.
    Static,
}
/// Three component angles in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TiltAngles {
    /// Longitudinal tilt.
    pub x: f32,
    /// Side tilt.
    pub y: f32,
    /// Planar rotation.
    pub z: f32,
}
/// Configuration for DeviceTilt.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DeviceTiltProps {
    /// The mode.
    pub mode: DeviceTiltMode,
    /// The from.
    pub from: TiltAngles,
    /// The to.
    pub to: TiltAngles,
    /// The progress.
    pub progress: Option<f32>,
    /// The perspective.
    pub perspective: f32,
    /// The scroll.
    pub scroll: Option<gui::ScrollHandle>,
    /// The scroll range.
    pub scroll_range: Option<(f32, f32)>,
    /// The viewport height.
    pub viewport_height: Option<f32>,
    /// The inert.
    pub inert: bool,
}
impl Default for DeviceTiltProps {
    fn default() -> Self {
        Self {
            mode: Default::default(),
            from: TiltAngles {
                x: 24.0,
                y: 0.0,
                z: 0.0,
            },
            to: Default::default(),
            progress: Default::default(),
            perspective: 1600.0,
            scroll: Default::default(),
            scroll_range: Default::default(),
            viewport_height: Default::default(),
            inert: Default::default(),
        }
    }
}
impl DeviceTiltProps {
    setters!(mode: DeviceTiltMode, from: TiltAngles, to: TiltAngles, progress: Option<f32>, perspective: f32, scroll: Option<gui::ScrollHandle>, scroll_range: Option<(f32,f32)>, viewport_height: Option<f32>, inert: bool);
}

fn finite(v: f32) -> f32 {
    if v.is_finite() { v.clamp(-85.0, 85.0) } else { 0.0 }
}
/// Interpolate normalized tilt before projection.
pub fn tilt_angles(from: TiltAngles, to: TiltAngles, progress: f32) -> TiltAngles {
    let t = unit(progress);
    let f = |a, b| {
        let a = finite(a);
        a + (finite(b) - a) * t
    };
    TiltAngles {
        x: f(from.x, to.x),
        y: f(from.y, to.y),
        z: f(from.z, to.z),
    }
}
/// Keep the supplied content live under a planar projection of its tilt.
pub fn device_tilt<M>(props: impl IntoValue<DeviceTiltProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let bounds = gui::Signal::new(gui::Bounds::default());
        let reduced = crate::motion::reduced();
        let angles = move || {
            if reduced {
                TiltAngles::default()
            } else {
                data.with(|p| {
                    let progress = p.progress.unwrap_or_else(|| {
                        if p.mode == DeviceTiltMode::Static {
                            return 0.0;
                        }
                        if let (Some(scroll), Some((start, end))) = (p.scroll, p.scroll_range) {
                            if end > start {
                                return unit((scroll.offset().1 - start) / (end - start));
                            }
                        }
                        if let Some(view) = p.viewport_height.filter(|v| v.is_finite() && *v > 0.0) {
                            let b = bounds.get();
                            return unit((view - (b.y + b.height / 2.0)) / (view / 2.0));
                        }
                        0.0
                    });
                    tilt_angles(p.from, p.to, progress)
                })
            }
        };
        let weight = move || data.with(|p| 1600.0 / positive(p.perspective).max(320.0)).min(2.0);
        div().named("device-tilt").on_measured(move |gui::Placed { bounds: b, .. }| bounds.set(*b)).child(
            div()
                .named("device-tilt-content")
                .inert(move || data.with(|p| p.inert))
                .scale_x(move || finite(angles().y * weight()).to_radians().cos())
                .scale_y(move || finite(angles().x * weight()).to_radians().cos())
                .rotate(move || angles().z)
                .child(children),
        )
    })
    .into_element()
}
