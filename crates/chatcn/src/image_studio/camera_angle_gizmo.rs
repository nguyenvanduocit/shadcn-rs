//! Orbit and tilt a virtual camera around the source image.

use super::relight_sphere::range;
use super::studio_parts::{action, arrow, card, character, checked, col, finite, heading, picture, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{DragPhase, Key, NamedKey, Role, Signal, text_bound};

/// Camera distance presets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraDistance {
    /// Close-up.
    Close,
    /// Standard composition.
    #[default]
    Medium,
    /// Wide composition.
    Wide,
}
impl CameraDistance {
    const ALL: [Self; 3] = [Self::Close, Self::Medium, Self::Wide];
    fn label(self) -> &'static str {
        match self {
            Self::Close => "Close",
            Self::Medium => "Medium",
            Self::Wide => "Wide",
        }
    }
    fn nearer(self) -> Self {
        if self == Self::Wide { Self::Medium } else { Self::Close }
    }
    fn farther(self) -> Self {
        if self == Self::Close { Self::Medium } else { Self::Wide }
    }
    fn extent(self) -> f32 {
        match self {
            Self::Close => 200.0,
            Self::Medium => 158.0,
            Self::Wide => 118.0,
        }
    }
}
/// An orbit, tilt and framing request.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraAngle {
    /// Orbit degrees.
    pub azimuth: f32,
    /// Tilt degrees.
    pub elevation: f32,
    /// Framing distance.
    pub distance: CameraDistance,
}
impl CameraAngle {
    fn normalized(self) -> Self {
        Self {
            azimuth: if self.azimuth.is_finite() {
                (self.azimuth + 180.0).rem_euclid(360.0) - 180.0
            } else {
                0.0
            },
            elevation: finite(self.elevation, -80.0, 80.0, 0.0),
            ..self
        }
    }
    /// Describe an angle in plain language.
    pub fn request(self) -> String {
        let angle = self.normalized();
        let side = if angle.azimuth.abs() < 0.5 {
            "front".into()
        } else {
            format!(
                "{:.0}° to the {}",
                angle.azimuth.abs(),
                if angle.azimuth < 0.0 { "left" } else { "right" }
            )
        };
        let height = if angle.elevation.abs() < 0.5 {
            "at eye level".into()
        } else {
            format!(
                "{:.0}° {}",
                angle.elevation.abs(),
                if angle.elevation < 0.0 { "below" } else { "above" }
            )
        };
        format!("{} shot from {side}, {height}", angle.distance.label())
    }
}
/// Configuration for camera angle gizmo.
#[non_exhaustive]
#[derive(Clone)]
pub struct CameraAngleGizmoProps {
    /// Source image.
    pub src: Value<Option<gui::ImageSource>>,
    /// Source description.
    pub alt: Value<String>,
    /// Source width over height.
    pub aspect_ratio: Value<f32>,
    /// Camera direction and distance.
    pub value: Bind<CameraAngle>,
    /// Request one completed angle.
    pub on_value_commit: Option<Callback<CameraAngle>>,
    /// Gizmo height.
    pub size: Value<f32>,
    /// Show preset angles.
    pub presets: Value<bool>,
    /// Show the natural-language request.
    pub request: Value<bool>,
    /// Disable while rendering.
    pub generating: Value<bool>,
    /// Progress label.
    pub generating_label: Value<String>,
    /// Lock the gizmo.
    pub disabled: Value<bool>,
}

impl Default for CameraAngleGizmoProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            alt: Value::Fixed(String::new()),
            aspect_ratio: Value::Fixed(0.8),
            value: Bind::default_value(CameraAngle::default()),
            on_value_commit: None,
            size: Value::Fixed(260.0),
            presets: Value::Fixed(true),
            request: Value::Fixed(true),
            generating: Value::Fixed(false),
            generating_label: Value::Fixed("Rendering this angle".into()),
            disabled: Value::Fixed(false),
        }
    }
}

impl CameraAngleGizmoProps {
    reactive!(src: Option<gui::ImageSource>, alt: String, aspect_ratio: f32, size: f32, presets: bool, request: bool, generating: bool, generating_label: String, disabled: bool);
    handler!(on_value_commit: CameraAngle);
    binding!(value, CameraAngle, value_model, default_value, on_value_change);
}

/// Orbit and tilt a virtual camera around the source image.
pub fn camera_angle_gizmo(props: CameraAngleGizmoProps) -> Element {
    component(move || {
        let model = use_model(props.value);
        let live = Signal::new(None::<CameraAngle>);
        let position = move || live.get().or_else(|| model.get()).unwrap_or_default().normalized();
        let generating = props.generating;
        let waiting = generating.clone();
        let disabled = props.disabled;
        let locked = move || read(&generating) || read(&disabled);
        let commit = props.on_value_commit;
        let gate = locked.clone();
        let update = Callback::new(move |(next, end): (CameraAngle, bool)| {
            if gui::untrack(&gate) {
                return;
            }
            let next = next.normalized();
            model.set(next);
            if end {
                if let Some(f) = &commit {
                    f.call(next);
                }
            }
        });
        let orbit = update.clone();
        let tilt = update.clone();
        let drag = update.clone();
        let keys = update.clone();
        let start = Signal::new(None::<(f32, f32, CameraAngle)>);
        let copy = crate::hooks::use_copy();
        let c = crate::use_chatcn();
        let interactive = locked.clone();
        let height = props.size;
        let ratio = props.aspect_ratio;
        card()
            .named("camera-angle-gizmo")
            .child(heading("Camera angle"))
            .child(
                col(0.0)
                    .named("camera-angle-gizmo-stage")
                    .position(Position::Relative)
                    .focusable()
                    .aria_label("Camera angle stage")
                    .height(move || finite(read(&height), 100.0, 500.0, 260.0))
                    .background(move || c.get().inset)
                    .radius(move || c.get().radius.lg)
                    .disabled(interactive)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .on_key_down(move |e| {
                        let current = gui::untrack(position);
                        let next = if character(e, "+") {
                            CameraAngle {
                                distance: current.distance.nearer(),
                                ..current
                            }
                        } else if character(e, "-") {
                            CameraAngle {
                                distance: current.distance.farther(),
                                ..current
                            }
                        } else if e.key == Key::Named(NamedKey::Home) {
                            CameraAngle::default()
                        } else {
                            let Some((x, y)) = arrow(e) else {
                                return false;
                            };
                            let step = if e.modifiers.shift { 15.0 } else { 5.0 };
                            CameraAngle {
                                azimuth: current.azimuth + x * step,
                                elevation: current.elevation - y * step,
                                ..current
                            }
                        };
                        keys.call((next, true));
                        true
                    })
                    .on_drag(move |e| match e.phase {
                        DragPhase::Start => start.set(Some((e.x, e.y, gui::untrack(position)))),
                        DragPhase::Move | DragPhase::End => {
                            if let Some((x, y, current)) = start.get_untracked() {
                                let next = CameraAngle {
                                    azimuth: current.azimuth + (e.x - x) * 180.0 / e.bounds.width.max(1.0),
                                    elevation: current.elevation + (y - e.y) * 120.0 / e.bounds.height.max(1.0),
                                    ..current
                                }
                                .normalized();
                                if e.phase == DragPhase::End {
                                    live.set(None);
                                    start.set(None);
                                } else {
                                    live.set(Some(next));
                                }
                                drag.call((next, e.phase == DragPhase::End));
                            }
                        }
                        DragPhase::Cancel => {
                            live.set(None);
                            start.set(None);
                        }
                    })
                    .child(
                        col(0.0)
                            .width(move || finite(read(&ratio), 0.3, 2.0, 0.8) * position().distance.extent())
                            .child(picture(move || read(&props.src), move || read(&props.alt), 132.0)),
                    )
                    .child(
                        gui::div()
                            .position(Position::Absolute)
                            .size(12.0)
                            .radius(6.0)
                            .pass_through()
                            .left(move || pct(50.0 + 42.0 * position().azimuth.to_radians().sin()))
                            .top(move || pct(50.0 - 40.0 * position().elevation.to_radians().sin()))
                            .background(move || c.get().accent)
                            .aria_hidden(true),
                    ),
            )
            .child(
                row(6.0)
                    .disabled(locked.clone())
                    .child(range(
                        "camera-angle-gizmo-orbit",
                        "Orbit",
                        -180.0,
                        180.0,
                        5.0,
                        move || position().azimuth,
                        move |azimuth| {
                            orbit.call((
                                CameraAngle {
                                    azimuth,
                                    ..gui::untrack(position)
                                },
                                true,
                            ));
                        },
                    ))
                    .child(range(
                        "camera-angle-gizmo-tilt",
                        "Tilt",
                        -80.0,
                        80.0,
                        5.0,
                        move || position().elevation,
                        move |elevation| {
                            tilt.call((
                                CameraAngle {
                                    elevation,
                                    ..gui::untrack(position)
                                },
                                true,
                            ));
                        },
                    )),
            )
            .child(
                row(4.0)
                    .disabled(locked.clone())
                    .children(CameraDistance::ALL.map(|distance| {
                        let update = update.clone();
                        action("camera-angle-gizmo-distance", distance.label(), move || {
                            update.call((
                                CameraAngle {
                                    distance,
                                    ..gui::untrack(position)
                                },
                                true,
                            ));
                        })
                        .aria_pressed(move || checked(position().distance == distance))
                    })),
            )
            .child(show(
                move || read(&props.presets),
                move || {
                    row(4.0).disabled(locked.clone()).children(
                        [
                            ("Front", 0.0, 0.0),
                            ("Three quarter", 45.0, 0.0),
                            ("Profile", 90.0, 0.0),
                            ("Overhead", 0.0, 65.0),
                        ]
                        .map(|(label, azimuth, elevation)| {
                            let update = update.clone();
                            action("camera-angle-gizmo-preset", label, move || {
                                update.call((
                                    CameraAngle {
                                        azimuth,
                                        elevation,
                                        ..gui::untrack(position)
                                    },
                                    true,
                                ));
                            })
                        }),
                    )
                },
            ))
            .child(show(
                move || read(&props.request),
                move || {
                    row(4.0)
                        .child(text_bound(move || position().request()).role(Role::Status))
                        .child(action("camera-angle-gizmo-copy", "Copy", move || {
                            copy.copy(gui::untrack(position).request())
                        }))
                },
            ))
            .child(show(
                move || read(&waiting),
                move || {
                    let label = props.generating_label.clone();
                    text_bound(move || read(&label)).role(Role::Status)
                },
            ))
    })
    .into_element()
}
