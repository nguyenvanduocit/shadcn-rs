//! Adjust a light direction and its physical controls.

use super::studio_parts::{action, card, col, finite, heading, picture, row};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{DragPhase, Role, Signal, text_bound};

/// Light position, strength and color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RelightValue {
    /// Orbit in degrees.
    pub azimuth: f32,
    /// Height in degrees.
    pub elevation: f32,
    /// Intensity in 0–2.
    pub intensity: f32,
    /// Softness in 0–1.
    pub softness: f32,
    /// Color temperature in kelvin.
    pub temperature: Option<f32>,
}
impl Default for RelightValue {
    fn default() -> Self {
        Self {
            azimuth: -40.0,
            elevation: 25.0,
            intensity: 1.0,
            softness: 0.55,
            temperature: None,
        }
    }
}
impl RelightValue {
    fn normalized(self) -> Self {
        Self {
            azimuth: if self.azimuth.is_finite() {
                (self.azimuth + 180.0).rem_euclid(360.0) - 180.0
            } else {
                0.0
            },
            elevation: finite(self.elevation, -90.0, 90.0, 0.0),
            intensity: finite(self.intensity, 0.0, 2.0, 1.0),
            softness: finite(self.softness, 0.0, 1.0, 0.55),
            temperature: self.temperature.map(|t| finite(t, 2700.0, 6500.0, 5000.0)),
        }
    }
}
/// An approximate preview of a light before the render returns.
#[derive(Clone)]
pub struct RelightPreviewProps {
    /// Decoded image.
    pub src: Value<Option<gui::ImageSource>>,
    /// Image description.
    pub alt: Value<String>,
    /// Light settings.
    pub value: Value<RelightValue>,
    /// Preview height in logical pixels.
    pub height: f32,
    /// Caption.
    pub label: String,
    /// Render pending.
    pub pending: Value<bool>,
}
impl Default for RelightPreviewProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            alt: Value::Fixed(String::new()),
            value: Value::Fixed(RelightValue::default()),
            height: 180.0,
            label: "Preview".into(),
            pending: Value::Fixed(false),
        }
    }
}
impl RelightPreviewProps {
    reactive!(src: Option<gui::ImageSource>,alt:String,value:RelightValue,pending:bool);
    setters!(height:f32,label:String);
}
/// Show a rough light approximation over the decoded image.
pub fn relight_preview(props: RelightPreviewProps) -> Element {
    component(move || {
        let value = props.value;
        col(4.0)
            .named("relight-preview")
            .child(gui::text(props.label))
            .child(
                col(0.0)
                    .position(Position::Relative)
                    .child(picture(
                        move || read(&props.src),
                        move || read(&props.alt),
                        props.height,
                    ))
                    .child(
                        gui::div()
                            .position(Position::Absolute)
                            .width(pct(100.0))
                            .height(pct(100.0))
                            .pass_through()
                            .background(move || {
                                let v = read(&value).normalized();
                                gui::Color::hex(if v.temperature.is_some_and(|t| t < 4500.0) {
                                    0xffc279
                                } else {
                                    0xd0e6ff
                                })
                                .opacity((v.intensity * 0.16).min(0.32))
                            }),
                    ),
            )
            .child(show(
                move || read(&props.pending),
                || gui::text("Relighting…").role(Role::Status),
            ))
    })
    .into_element()
}
/// Provide range handling for relight preview props.
pub(super) fn range(
    name: &'static str,
    label: &'static str,
    min: f32,
    max: f32,
    step: f32,
    current: impl Fn() -> f32 + Clone + 'static,
    change: impl Fn(f32) + Clone + 'static,
) -> gui::Div {
    col(4.0)
        .role(Role::Group)
        .aria_label(label)
        .min_width(86.0)
        .flex_grow(1.0)
        .child(component(move || {
            let display = current.clone();
            let source = current.clone();
            let first = gui::untrack(|| finite(source(), min, max, min));
            let values = Signal::new(vec![f64::from(first)]);
            let _sync = gui::watch(
                move || finite(source(), min, max, min).to_bits(),
                move |value, _| values.set(vec![f64::from(f32::from_bits(*value))]),
            );
            col(4.0)
                .child(text_bound(move || {
                    let value = display();
                    if step < 1.0 {
                        format!("{label} · {value:.2}")
                    } else {
                        format!("{label} · {value:.0}")
                    }
                }))
                .child(
                    shadcn::slider(shadcn::Orientation::Horizontal)
                        .named(name)
                        .min(f64::from(min))
                        .max(f64::from(max))
                        .step(f64::from(step))
                        .model(values)
                        .on_change(move |next: Vec<f64>| {
                            if let Some(next) = next.first() {
                                change(finite(crate::observability::parts::narrow(*next), min, max, min));
                            }
                        }),
                )
        }))
}

/// Configuration for relight sphere.
#[non_exhaustive]
#[derive(Clone)]
pub struct RelightSphereProps {
    /// Light parameters.
    pub value: Bind<RelightValue>,
    /// Report one completed change.
    pub on_value_commit: Option<Callback<RelightValue>>,
    /// Sphere diameter.
    pub size: Value<f32>,
    /// Show the preset row.
    pub presets: Value<bool>,
    /// Show secondary controls.
    pub controls: Value<bool>,
    /// Show the color-temperature control.
    pub temperature: Value<Option<bool>>,
    /// Disable while rendering.
    pub applying: Value<bool>,
    /// Pending status label.
    pub applying_label: Value<String>,
    /// Lock controls.
    pub disabled: Value<bool>,
}

impl Default for RelightSphereProps {
    fn default() -> Self {
        Self {
            value: Bind::default_value(RelightValue::default()),
            on_value_commit: None,
            size: Value::Fixed(176.0),
            presets: Value::Fixed(true),
            controls: Value::Fixed(true),
            temperature: Value::Fixed(None),
            applying: Value::Fixed(false),
            applying_label: Value::Fixed("Relighting".into()),
            disabled: Value::Fixed(false),
        }
    }
}

impl RelightSphereProps {
    reactive!(size: f32, presets: bool, controls: bool, temperature: Option<bool>, applying: bool, applying_label: String, disabled: bool);
    handler!(on_value_commit: RelightValue);
    binding!(value, RelightValue, value_model, default_value, on_value_change);
}

/// Adjust a light direction and its physical controls.
pub fn relight_sphere(props: RelightSphereProps) -> Element {
    component(move || {
        let model = use_model(props.value);
        let applying = props.applying.clone();
        let disabled = props.disabled;
        let locked = move || read(&applying) || read(&disabled);
        let preview = Signal::new(None::<RelightValue>);
        let start = Signal::new(None::<(f32, f32, RelightValue)>);
        let value = move || preview.get().or_else(|| model.get()).unwrap_or_default().normalized();
        let readout = move || model.get().unwrap_or_default().normalized();
        let commit = props.on_value_commit;
        let gate = locked.clone();
        let update = Callback::new(move |(value, end): (RelightValue, bool)| {
            if gui::untrack(&gate) {
                return;
            }
            let value = value.normalized();
            model.set(value);
            if end {
                if let Some(f) = &commit {
                    f.call(value);
                }
            }
        });
        let drag = update.clone();
        let az = update.clone();
        let el = update.clone();
        let size = props.size;
        let c = crate::use_chatcn();
        let locking = locked.clone();
        let lock_stage = locked.clone();
        let size_cursor = size.clone();
        card()
            .named("relight-sphere")
            .child(heading("Light direction"))
            .child(
                gui::div()
                    .named("relight-sphere-stage")
                    .position(Position::Relative)
                    .size(move || finite(read(&size), 64.0, 400.0, 176.0))
                    .radius(200.0)
                    .background(move || c.get().inset)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .disabled(lock_stage)
                    .aria_hidden(true)
                    .on_drag(move |e| match e.phase {
                        DragPhase::Start => start.set(Some((e.x, e.y, gui::untrack(value)))),
                        DragPhase::Move | DragPhase::End => {
                            if let Some((x, y, initial)) = start.get_untracked() {
                                let next = RelightValue {
                                    azimuth: initial.azimuth + (e.x - x) * 180.0 / e.bounds.width.max(1.0),
                                    elevation: initial.elevation + (y - e.y) * 180.0 / e.bounds.height.max(1.0),
                                    ..initial
                                }
                                .normalized();
                                if e.phase == DragPhase::End {
                                    preview.set(None);
                                    start.set(None);
                                } else {
                                    preview.set(Some(next));
                                }
                                drag.call((next, e.phase == DragPhase::End));
                            }
                        }
                        DragPhase::Cancel => {
                            start.set(None);
                            preview.set(None);
                        }
                    })
                    .child(
                        gui::div()
                            .position(Position::Absolute)
                            .size(24.0)
                            .radius(12.0)
                            .left({
                                let size = size_cursor.clone();
                                move || {
                                    let v = value();
                                    finite(read(&size), 64.0, 400.0, 176.0)
                                        * (0.5 + 0.36 * v.azimuth.to_radians().sin())
                                }
                            })
                            .top(move || {
                                let v = value();
                                finite(read(&size_cursor), 64.0, 400.0, 176.0)
                                    * (0.5 - 0.36 * v.elevation.to_radians().sin())
                            })
                            .background(move || c.get().accent)
                            .pass_through(),
                    ),
            )
            .child(
                row(6.0)
                    .child(
                        range(
                            "relight-sphere-orbit",
                            "Light direction",
                            -180.0,
                            180.0,
                            5.0,
                            move || readout().azimuth,
                            move |v| {
                                az.call((
                                    RelightValue {
                                        azimuth: v,
                                        ..gui::untrack(readout)
                                    },
                                    true,
                                ));
                            },
                        )
                        .disabled(locking.clone()),
                    )
                    .child(
                        range(
                            "relight-sphere-elevation",
                            "Light height",
                            -90.0,
                            90.0,
                            5.0,
                            move || readout().elevation,
                            move |v| {
                                el.call((
                                    RelightValue {
                                        elevation: v,
                                        ..gui::untrack(readout)
                                    },
                                    true,
                                ));
                            },
                        )
                        .disabled(locking),
                    ),
            )
            .child(show(move || read(&props.presets), {
                let update = update.clone();
                let locked = locked.clone();
                move || {
                    row(4.0).disabled(locked.clone()).children(
                        [
                            ("Front", 0.0, 25.0),
                            ("Side", 90.0, 25.0),
                            ("Rim", 165.0, 20.0),
                            ("Top", 0.0, 75.0),
                        ]
                        .map(|(label, azimuth, elevation)| {
                            let update = update.clone();
                            action("relight-sphere-preset", label, move || {
                                update.call((
                                    RelightValue {
                                        azimuth,
                                        elevation,
                                        ..gui::untrack(readout)
                                    },
                                    true,
                                ));
                            })
                        }),
                    )
                }
            }))
            .child(show(
                move || read(&props.controls),
                move || {
                    let intensity = update.clone();
                    let soft = update.clone();
                    let temp = update.clone();
                    let temp_show = props.temperature.clone();
                    col(4.0)
                        .disabled(locked.clone())
                        .child(range(
                            "relight-sphere-intensity",
                            "Intensity",
                            0.0,
                            2.0,
                            0.05,
                            move || readout().intensity,
                            move |v| {
                                intensity.call((
                                    RelightValue {
                                        intensity: v,
                                        ..gui::untrack(readout)
                                    },
                                    true,
                                ));
                            },
                        ))
                        .child(range(
                            "relight-sphere-softness",
                            "Softness",
                            0.0,
                            1.0,
                            0.05,
                            move || readout().softness,
                            move |v| {
                                soft.call((
                                    RelightValue {
                                        softness: v,
                                        ..gui::untrack(readout)
                                    },
                                    true,
                                ));
                            },
                        ))
                        .child(show(
                            move || read(&temp_show).unwrap_or_else(|| readout().temperature.is_some()),
                            move || {
                                let temp = temp.clone();
                                range(
                                    "relight-sphere-temperature",
                                    "Temperature (K)",
                                    2700.0,
                                    6500.0,
                                    100.0,
                                    move || readout().temperature.unwrap_or(5000.0),
                                    move |v| {
                                        temp.call((
                                            RelightValue {
                                                temperature: Some(v),
                                                ..gui::untrack(readout)
                                            },
                                            true,
                                        ));
                                    },
                                )
                            },
                        ))
                },
            ))
            .child(show(
                move || read(&props.applying),
                move || {
                    let label = props.applying_label.clone();
                    text_bound(move || read(&label)).role(Role::Status)
                },
            ))
    })
    .into_element()
}
