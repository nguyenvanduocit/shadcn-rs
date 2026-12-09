//! Ordered camera moves with editable direction, intensity and readable prompt text.
use super::parts::{Range, action, animate, col, local, narrow, panel, quiet, range, row, status, title, toggle, unit};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Interaction, Signal};
/// Camera motion in the clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CameraMoveId {
    /// The pan case.
    #[default]
    Pan,
    /// The tilt case.
    Tilt,
    /// The dolly case.
    Dolly,
    /// The orbit case.
    Orbit,
    /// The zoom case.
    Zoom,
    /// The roll case.
    Roll,
}
/// The direction of motion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CameraDirection {
    /// The positive case.
    #[default]
    Positive,
    /// The negative case.
    Negative,
}
/// A camera move selected for a shot.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CameraMove {
    /// Stable identifier.
    pub id: CameraMoveId,
    /// The direction for this record.
    pub direction: CameraDirection,
    /// The intensity for this record.
    pub intensity: f64,
}

impl CameraMove {
    setters!(id: CameraMoveId, direction: CameraDirection, intensity: f64);
}
/// Words for a camera move and its directions.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CameraMoveInfo {
    /// Display label.
    pub label: String,
    /// The hint for this record.
    pub hint: String,
    /// The positive for this record.
    pub positive: String,
    /// The negative for this record.
    pub negative: String,
}

impl CameraMoveInfo {
    setters!(label: String, hint: String, positive: String, negative: String);
}
/// Inputs for [`camera_motion_picker`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CameraMotionPickerProps {
    /// The value for this configuration.
    pub value: Option<Vec<CameraMove>>,
    /// Initial value when uncontrolled.
    pub default_value: Vec<CameraMove>,
    /// Callback invoked for value change.
    pub on_value_change: Option<gui::Callback<Vec<CameraMove>>>,
    /// The moves for this configuration.
    pub moves: Vec<CameraMoveId>,
    /// The max for this configuration.
    pub max: usize,
    /// Initial intensity when uncontrolled.
    pub default_intensity: f64,
    /// The info for this configuration.
    pub info: Option<gui::Derive<CameraMoveId, CameraMoveInfo>>,
    /// The none label for this configuration.
    pub none_label: String,
    /// Display label.
    pub label: String,
    /// Whether to hide the summary.
    pub hide_summary: bool,
    /// Whether input is disabled.
    pub disabled: bool,
}
impl Default for CameraMotionPickerProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            default_value: Default::default(),
            on_value_change: Default::default(),
            moves: CameraMoveId::ALL.to_vec(),
            max: 3,
            default_intensity: 0.5,
            info: Default::default(),
            none_label: "Static camera".into(),
            label: "Camera motion".into(),
            hide_summary: Default::default(),
            disabled: Default::default(),
        }
    }
}
impl CameraMotionPickerProps {
    setters!(value: Option<Vec<CameraMove>>, default_value: Vec<CameraMove>, moves: Vec<CameraMoveId>, max: usize, default_intensity: f64, info: Option<gui::Derive<CameraMoveId,CameraMoveInfo>>, none_label: String, label: String, hide_summary: bool, disabled: bool);
    /// Set the handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(Vec<CameraMove>) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the camera motion picker.
pub fn camera_motion_picker<M>(props: impl IntoValue<CameraMotionPickerProps, M>) -> Element {
    let props: Value<CameraMotionPickerProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (read, set) = local(data.with_untracked(|p| p.default_value.clone()), move || {
            data.with(|p| p.value.clone())
        });
        let moves = Computed::new(move || data.with(|p| p.moves.clone()));
        let selected = Computed::new(move || {
            let mut seen = Vec::new();
            read()
                .into_iter()
                .filter(|m| {
                    moves.with(|v| v.contains(&m.id)) && !seen.contains(&m.id) && {
                        seen.push(m.id);
                        true
                    }
                })
                .collect::<Vec<_>>()
        });
        let disabled = move || data.with(|p| p.disabled);
        let info = move |id| data.with(|p| p.info.as_ref().map(|f| f.call(id)).unwrap_or_else(|| id.info()));
        let change = move |id, op: MoveEdit| {
            if gui::untrack(disabled) {
                return;
            }
            let mut next = selected.get_untracked();
            if let Some(m) = next.iter_mut().find(|m| m.id == id) {
                match op {
                    MoveEdit::Toggle => next.retain(|m| m.id != id),
                    MoveEdit::Direction => m.direction = m.direction.flip(),
                    MoveEdit::Strength(v) => m.intensity = unit(v),
                }
            } else if matches!(op, MoveEdit::Toggle)
                && moves.with_untracked(|m| m.contains(&id))
                && next.len() < data.with_untracked(|p| p.max)
            {
                next.push(
                    CameraMove::default()
                        .id(id)
                        .intensity(unit(data.with_untracked(|p| p.default_intensity))),
                );
            } else {
                return;
            }
            set(next, latest.now(|p| p.on_value_change.clone()));
        };
        panel("camera-motion-picker")
            .child(title(move || data.with(|p| p.label.clone())))
            .child(row(5.0).flex_wrap(true).child(each(
                move || moves.get(),
                |k| *k,
                move |k| {
                    let id = k.key();
                    let picked = move || selected.with(|v| v.iter().any(|m| m.id == id));
                    let full = move || !picked() && selected.with(Vec::len) >= data.with(|p| p.max);
                    let it = Interaction::new();
                    let phase = Signal::new(0.0);
                    let playing = move || {
                        !disabled() && !gui::environment::reduced_motion() && (it.hovered() || it.focused() || picked())
                    };
                    animate(playing, move |dt| phase.update(|v| *v = (*v + dt / 1.6).fract()));
                    let motion = move || {
                        let selected_move = selected.with(|v| v.iter().find(|m| m.id == id).cloned());
                        let sign = if selected_move
                            .as_ref()
                            .is_some_and(|m| m.direction == CameraDirection::Negative)
                        {
                            -1.0
                        } else {
                            1.0
                        };
                        let amplitude = selected_move.map_or(0.5, |m| unit(m.intensity));
                        let wave = if gui::environment::reduced_motion() {
                            0.6
                        } else if playing() {
                            (phase.get() * std::f64::consts::TAU).sin()
                        } else {
                            0.0
                        };
                        narrow(wave * amplitude * sign)
                    };
                    col(4.0)
                        .width(106.0)
                        .interaction(it)
                        .child(
                            gui::div()
                                .height(38.0)
                                .position(Position::Relative)
                                .overflow(Overflow::Hidden)
                                .background(move || c.get().inset)
                                .aria_hidden(true)
                                .child(
                                    gui::div()
                                        .position(Position::Absolute)
                                        .size(13.0)
                                        .radius(2.0)
                                        .top(12.0)
                                        .left(45.0)
                                        .translate_x(move || {
                                            if matches!(id, CameraMoveId::Pan | CameraMoveId::Orbit) {
                                                motion() * 27.0
                                            } else {
                                                0.0
                                            }
                                        })
                                        .translate_y(move || match id {
                                            CameraMoveId::Tilt => motion() * 15.0,
                                            CameraMoveId::Dolly => motion() * 7.0,
                                            _ => 0.0,
                                        })
                                        .scale_y(move || {
                                            if matches!(id, CameraMoveId::Zoom | CameraMoveId::Dolly) {
                                                1.0 + motion() * 0.65
                                            } else {
                                                1.0
                                            }
                                        })
                                        .scale_x(move || match id {
                                            CameraMoveId::Orbit => 1.0 - motion().abs() * 0.6,
                                            CameraMoveId::Zoom | CameraMoveId::Dolly => 1.0 + motion() * 0.65,
                                            _ => 1.0,
                                        })
                                        .rotate(move || {
                                            if id == CameraMoveId::Roll {
                                                motion() * 70.0
                                            } else if id == CameraMoveId::Orbit {
                                                motion() * 30.0
                                            } else {
                                                0.0
                                            }
                                        })
                                        .background(move || c.get().accent),
                                ),
                        )
                        .child(toggle(
                            action(
                                "camera-motion-picker-tile",
                                move || info(id).label,
                                disabled,
                                move || change(id, MoveEdit::Toggle),
                            )
                            .unavailable(full)
                            .interaction(it)
                            .aria_label(move || Some(format!("{}: {}", info(id).label, info(id).hint))),
                            picked,
                        ))
                },
            )))
            .child(show(
                move || selected.with(Vec::len) >= data.with(|p| p.max),
                move || quiet(c, || "Remove one move to add another.".into()),
            ))
            .child(col(4.0).child(super::parts::keyed(
                move || selected.get(),
                |m| m.id,
                move |m| {
                    let id = m.key();
                    let strength = move || unit(m.item().intensity);
                    let words = move || {
                        let desc = info(id);
                        match m.item().direction {
                            CameraDirection::Positive => desc.positive,
                            CameraDirection::Negative => desc.negative,
                        }
                    };
                    row(7.0)
                        .child(quiet(c, move || {
                            format!(
                                "{}. {}",
                                selected.with(|v| v
                                    .iter()
                                    .position(|m| m.id == id)
                                    .unwrap_or_default()
                                    .saturating_add(1)),
                                info(id).label
                            )
                        }))
                        .child(
                            action("camera-motion-picker-direction", words, disabled, move || {
                                change(id, MoveEdit::Direction)
                            })
                            .on_key_down(move |e| {
                                if !gui::untrack(disabled)
                                    && (e.is(gui::NamedKey::ArrowLeft) || e.is(gui::NamedKey::ArrowRight))
                                {
                                    change(id, MoveEdit::Direction);
                                    true
                                } else {
                                    false
                                }
                            }),
                        )
                        .child(range(
                            "camera-motion-picker-strength",
                            move || format!("{} strength", info(id).label),
                            strength,
                            || Range {
                                min: 0.0,
                                max: 1.0,
                                step: 0.05,
                                shift: 0.05,
                                page: 0.25,
                            },
                            move || format!("{:.0}%", strength() * 100.0),
                            disabled,
                            move |v| change(id, MoveEdit::Strength((v / 0.05).round() * 0.05)),
                        ))
                },
            )))
            .child(show(
                move || !data.with(|p| p.hide_summary),
                move || {
                    status(move || {
                        selected.with(|v| {
                            if v.is_empty() {
                                data.with(|p| p.none_label.clone())
                            } else {
                                describe(v, info)
                            }
                        })
                    })
                },
            ))
    })
    .into_element()
}

enum MoveEdit {
    Toggle,
    Direction,
    Strength(f64),
}
impl CameraDirection {
    fn flip(self) -> Self {
        match self {
            Self::Positive => Self::Negative,
            Self::Negative => Self::Positive,
        }
    }
}
impl CameraMoveId {
    /// All available camera moves.
    pub const ALL: [Self; 6] = [Self::Pan, Self::Tilt, Self::Dolly, Self::Orbit, Self::Zoom, Self::Roll];
    /// Default presentation for this move.
    #[must_use]
    pub fn info(self) -> CameraMoveInfo {
        let (label, hint, positive, negative) = match self {
            Self::Pan => ("Pan", "Turns horizontally", "right", "left"),
            Self::Tilt => ("Tilt", "Turns vertically", "up", "down"),
            Self::Dolly => ("Dolly", "Moves the camera closer or farther", "in", "out"),
            Self::Orbit => ("Orbit", "Moves around the subject", "left", "right"),
            Self::Zoom => ("Zoom", "Changes the field of view", "in", "out"),
            Self::Roll => ("Roll", "Rotates the horizon", "clockwise", "counterclockwise"),
        };
        CameraMoveInfo::default()
            .label(label.into())
            .hint(hint.into())
            .positive(positive.into())
            .negative(negative.into())
    }
}
/// Describe ordered moves with their strength.
#[must_use]
pub fn describe_camera_moves(moves: &[CameraMove]) -> String {
    describe(moves, CameraMoveId::info)
}
fn describe(moves: &[CameraMove], info: impl Fn(CameraMoveId) -> CameraMoveInfo) -> String {
    moves
        .iter()
        .map(|m| {
            let desc = info(m.id);
            format!(
                "{} {} {:.0}%",
                desc.label,
                match m.direction {
                    CameraDirection::Positive => desc.positive,
                    CameraDirection::Negative => desc.negative,
                },
                unit(m.intensity) * 100.0
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}
