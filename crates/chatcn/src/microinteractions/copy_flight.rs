//! Copy flight interaction.

use super::run_check::{icon_mark, pointer_motion, row};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Signal, div, text_bound};
use std::time::Duration;

struct CopyRequest {
    id: u64,
    text: String,
    geometry: Option<(gui::Bounds, f32, f32)>,
}

#[derive(Clone, Debug, PartialEq)]
struct CopyVisual {
    id: u64,
    source: gui::Bounds,
    target_x: f32,
    target_y: f32,
    lines: Vec<f32>,
    selecting: bool,
}

/// Button height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CopyFlightSize {
    /// Small.
    #[default]
    Small,
    /// Medium.
    Medium,
}
/// Button surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CopyFlightVariant {
    /// Quiet.
    #[default]
    Ghost,
    /// Outline.
    Outline,
    /// Secondary fill.
    Subtle,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct CopyFlightProps {
    /// value setting.
    pub value: String,
    /// from setting.
    pub from: Option<gui::Bounds>,
    /// label setting.
    pub label: Option<String>,
    /// copied label setting.
    pub copied_label: String,
    /// hold ms setting.
    pub hold_ms: u64,
    /// show lines setting.
    pub show_lines: bool,
    /// size setting.
    pub size: CopyFlightSize,
    /// variant setting.
    pub variant: CopyFlightVariant,
    /// on copy setting.
    pub on_copy: Option<gui::Callback<String>>,
}
impl Default for CopyFlightProps {
    fn default() -> Self {
        Self {
            value: "".into(),
            from: Default::default(),
            label: Some("Copy".into()),
            copied_label: "Copied".into(),
            hold_ms: 1_600,
            show_lines: true,
            size: Default::default(),
            variant: Default::default(),
            on_copy: None,
        }
    }
}
impl CopyFlightProps {
    setters!(value: String, from: Option<gui::Bounds>, label: Option<String>, copied_label: String, hold_ms: u64, show_lines: bool, size: CopyFlightSize, variant: CopyFlightVariant);
    /// Install the on copy callback.
    #[must_use]
    pub fn on_copy(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_copy = Some(gui::Callback::new(f));
        self
    }
}

/// Build the copy flight.
pub fn copy_flight<M>(props: impl IntoValue<CopyFlightProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let receipt = Signal::new(None::<(u64, usize)>);
        let generation = Signal::new(0_u64);
        let flight = Signal::new(None::<CopyVisual>);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let animation_timer = crate::generative_ui::parts::Timer::scoped();
        let reply = gui::port(
            move |(result, CopyRequest { id, text, geometry }): (gui::clipboard::Wrote, CopyRequest)| {
                if result.is_err() || generation.get_untracked() != id {
                    return;
                }
                let hold = source.now(|p| p.hold_ms);
                let lines = text.lines().count();
                receipt.set(Some((id, lines)));
                timer.start(Duration::from_millis(hold), move || receipt.set(None));
                if let Some((source, target_x, target_y)) = geometry {
                    // A line must occupy at least one logical pixel in the miniature.
                    let slots = (0..180_u16).take_while(|i| f32::from(*i) < source.height);
                    let line_widths = text
                        .lines()
                        .zip(slots)
                        .map(|(line, _)| {
                            let chars = u16::try_from(line.chars().count()).unwrap_or(u16::MAX);
                            (f32::from(chars) * 6.0).clamp(6.0, source.width)
                        })
                        .collect::<Vec<_>>();
                    let select_ms = u64::try_from(lines)
                        .unwrap_or(u64::MAX)
                        .saturating_mul(28)
                        .clamp(28, 320);
                    let visual = CopyVisual {
                        id,
                        source,
                        target_x,
                        target_y,
                        lines: line_widths,
                        selecting: true,
                    };
                    flight.set(Some(visual.clone()));
                    let cleanup = animation_timer.clone();
                    animation_timer.start(Duration::from_millis(select_ms), move || {
                        if generation.get_untracked() == id && !crate::motion::reduced() {
                            let mut next = visual.clone();
                            next.selecting = false;
                            flight.set(Some(next));
                            cleanup.start(Duration::from_millis(420), move || flight.set(None));
                        } else if generation.get_untracked() == id {
                            flight.set(None);
                        }
                    });
                }
                if let Some(f) = source.now(|p| p.on_copy.clone()) {
                    let _ = f.call(text);
                }
            },
        );
        let label = move || {
            p.with(|p| {
                if let Some((_, lines)) = receipt.get() {
                    if p.show_lines && lines > 0 {
                        format!(
                            "{} {lines} {}",
                            p.copied_label,
                            if lines == 1 { "line" } else { "lines" }
                        )
                    } else {
                        p.copied_label.clone()
                    }
                } else {
                    p.label.clone().unwrap_or_else(|| "Copy".into())
                }
            })
        };
        let control = shadcn::button(
            move || {
                p.with(|p| match p.variant {
                    CopyFlightVariant::Ghost => shadcn::ButtonVariant::Ghost,
                    CopyFlightVariant::Outline => shadcn::ButtonVariant::Outline,
                    CopyFlightVariant::Subtle => shadcn::ButtonVariant::Secondary,
                })
            },
            shadcn::ButtonSize::Sm,
        )
        .named("copy-flight-copy")
        .aria_label(label)
        .min_height(move || {
            if p.with(|p| p.size == CopyFlightSize::Medium) {
                36.0
            } else {
                28.0
            }
        })
        .child(
            row()
                .child(dynamic_view(
                    move || receipt.get().is_some(),
                    |copied| icon_mark(if *copied { Icon::Check } else { Icon::Copy }, 16.0),
                ))
                .child(show(move || p.with(|p| p.label.is_some()), move || text_bound(label))),
        )
        .on_click(move |event| {
            let next = generation.get_untracked().wrapping_add(1);
            generation.set(next);
            flight.set(None);
            let (value, from) = source.now(|p| (p.value.clone(), p.from));
            let origin = if pointer_motion() {
                from.filter(|b| super::send_morph::valid_bounds(*b) && b.width >= 6.0)
                    .map(|from| (from, event.bounds.x, event.bounds.y))
            } else {
                None
            };
            gui::clipboard::write(
                value.clone(),
                CopyRequest {
                    id: next,
                    text: value,
                    geometry: origin,
                },
                reply,
            );
        });
        div()
            .named("copy-flight")
            .position(Position::Relative)
            .child(control)
            .child(show(
                move || receipt.get().is_some(),
                move || crate::agents::parts::announcer("copy-flight-confirmation", move || Some(label())),
            ))
            .child(dynamic_view(
                move || {
                    if crate::motion::reduced() {
                        return None;
                    }
                    flight.with(|visual| visual.as_ref().map(|v| (v.id, v.selecting)))
                },
                move |id| {
                    if id.is_none() {
                        return div();
                    }
                    let Some(visual) = flight.get_untracked() else {
                        return div();
                    };
                    let from = visual.source;
                    let (dx, dy) = (from.x - visual.target_x, from.y - visual.target_y);
                    let height = from.height.clamp(12.0, 180.0);
                    let lines = f32::from(u16::try_from(visual.lines.len()).unwrap_or(u16::MAX).max(1));
                    let sheet = div()
                        .position(Position::Absolute)
                        .left(if visual.selecting { dx } else { 0.0 })
                        .top(if visual.selecting { dy } else { 0.0 })
                        .aria_hidden(true)
                        .inert(true)
                        .width(from.width.clamp(20.0, 380.0))
                        .height(height)
                        .radius(move || c.get().radius.sm)
                        .children(visual.lines.into_iter().enumerate().map(|(i, width)| {
                            let index = f32::from(u16::try_from(i).unwrap_or(u16::MAX));
                            let band = div()
                                .position(Position::Absolute)
                                .left(0.0)
                                .top(height * index / lines)
                                .width(width.min(380.0))
                                .height(height / lines)
                                .background(move || c.get().accent.opacity(0.35));
                            if visual.selecting {
                                band.animation(crate::motion::fade_in(0.025).delay((index * 0.028).min(0.295)))
                            } else {
                                band
                            }
                        }));
                    if visual.selecting {
                        return sheet;
                    }
                    sheet.animation(gui::Animation::new(
                        vec![
                            Keyframe::new(
                                0.0,
                                Pose::default()
                                    .translate_x(Some(Calc::px(dx)))
                                    .translate_y(Some(Calc::px(dy))),
                            ),
                            Keyframe::new(
                                0.55,
                                Pose::default()
                                    .translate_x(Some(Calc::px(dx * 0.45)))
                                    .translate_y(Some(Calc::px(dy * 0.45 - 20.0)))
                                    .scale(Some(0.55)),
                            ),
                            Keyframe::new(1.0, Pose::default().scale(Some(0.12)).opacity(Some(0.0))),
                        ],
                        0.42,
                        crate::motion::EASE_OUT,
                    ))
                },
            ))
            .into_element()
    })
    .into_element()
}
