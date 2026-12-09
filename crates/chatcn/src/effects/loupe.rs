//! Inspect a decoded image with a pointer, touch or keyboard lens.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{count_float, size, unit};
use super::pixel_image::EffectRaster;
use super::threshold_reveal::decoded_photo;
use crate::data::parts::{canvas, stroke};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{
    Bind, DragPhase, Interaction, Live, NamedKey, PathBuilder, PointerKind, Role, Signal, clock, div, text_bound,
};
use std::time::Duration;

/// Aperture shape of the lens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoupeShape {
    /// Rounded lens.
    #[default]
    Circle,
    /// Square inspection box.
    Square,
}
fn zoom_step(levels: &[f32], current: f32, up: bool) -> Option<f32> {
    let levels = levels
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v >= 1.0 && *v <= 64.0);
    if up {
        levels.filter(|v| *v > current).min_by(f32::total_cmp)
    } else {
        levels.filter(|v| *v < current).max_by(f32::total_cmp)
    }
}

/// Inputs to [loupe].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct LoupeProps {
    /// image.
    pub image: Option<EffectRaster>,
    /// alt.
    pub alt: String,
    /// zoom.
    pub zoom: Bind<f32>,
    /// zoom levels.
    pub zoom_levels: Vec<f32>,
    /// diameter.
    pub diameter: f32,
    /// shape.
    pub shape: LoupeShape,
    /// grid from.
    pub grid_from: f32,
    /// width.
    pub width: f32,
    /// height.
    pub height: Option<f32>,
    /// aspect ratio.
    pub aspect_ratio: Option<f32>,
    /// hint.
    pub hint: String,
}

impl Default for LoupeProps {
    fn default() -> Self {
        Self {
            image: Default::default(),
            alt: Default::default(),
            zoom: Bind::default_value(4.0),
            zoom_levels: vec![2.0, 4.0, 8.0],
            diameter: 176.0,
            shape: Default::default(),
            grid_from: 8.0,
            width: 360.0,
            height: Default::default(),
            aspect_ratio: Default::default(),
            hint: "Use the arrow keys to move, Shift for larger steps, plus or minus to zoom, and Escape to hide."
                .into(),
        }
    }
}

impl LoupeProps {
    /// Set image.
    #[must_use]
    pub fn image(mut self, value: Option<EffectRaster>) -> Self {
        self.image = value;
        self
    }

    /// Set alt.
    #[must_use]
    pub fn alt(mut self, value: String) -> Self {
        self.alt = value;
        self
    }

    /// Set zoom.
    #[must_use]
    pub fn zoom(mut self, value: Bind<f32>) -> Self {
        self.zoom = value;
        self
    }

    /// Set zoom levels.
    #[must_use]
    pub fn zoom_levels(mut self, value: Vec<f32>) -> Self {
        self.zoom_levels = value;
        self
    }

    /// Set diameter.
    #[must_use]
    pub fn diameter(mut self, value: f32) -> Self {
        self.diameter = value;
        self
    }

    /// Set shape.
    #[must_use]
    pub fn shape(mut self, value: LoupeShape) -> Self {
        self.shape = value;
        self
    }

    /// Set grid from.
    #[must_use]
    pub fn grid_from(mut self, value: f32) -> Self {
        self.grid_from = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set height.
    #[must_use]
    pub fn height(mut self, value: Option<f32>) -> Self {
        self.height = value;
        self
    }

    /// Set aspect ratio.
    #[must_use]
    pub fn aspect_ratio(mut self, value: Option<f32>) -> Self {
        self.aspect_ratio = value;
        self
    }

    /// Set hint.
    #[must_use]
    pub fn hint(mut self, value: String) -> Self {
        self.hint = value;
        self
    }
}

/// Inspect a decoded image with a pointer, touch or keyboard lens.
pub fn loupe<M>(props: impl IntoValue<LoupeProps, M>) -> Element {
    let props: Value<LoupeProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let zoom = once::use_model(data.with_untracked(|p| p.zoom.clone()));
        let zoomed = move || size(zoom.get().unwrap_or(4.0), 4.0).clamp(1.0, 64.0);
        let interaction = Interaction::new();
        let pointer = Signal::new(None::<(f32, f32)>);
        let key = Signal::new((0.5_f32, 0.5_f32));
        let direct = Signal::new(false);
        let dismissed = Signal::new(false);
        let holding = Signal::new(false);
        let origin = Signal::new(None::<(f32, f32)>);
        let timer = Signal::new(None::<clock::TimerId>);
        let w = move || size(data.with(|p| p.width), 360.0);
        let h = move || {
            data.with(|p| {
                p.height
                    .filter(|height| height.is_finite() && *height > 0.0)
                    .unwrap_or_else(|| {
                        w() / size(
                            p.aspect_ratio
                                .unwrap_or_else(|| p.image.as_ref().map_or(1.5, EffectRaster::aspect)),
                            1.5,
                        )
                    })
            })
        };
        let lens = move || size(data.with(|p| p.diameter), 176.0).min(w()).min(h());
        let source = Computed::new(move || data.with(|p| p.image.as_ref().and_then(|r| r.original())));
        let shown = move || {
            source.with(Option::is_some)
                && !dismissed.get()
                && (holding.get() || pointer.with(Option::is_some) || interaction.focus_visible())
        };
        let point = move || {
            if direct.get() {
                key.get()
            } else {
                pointer.get().unwrap_or_else(|| key.get())
            }
        };
        let target = move || {
            let (u, v) = point();
            let x = u * w();
            let y = v * h();
            let y = if holding.get() { y - lens() * 0.65 } else { y };
            (
                (x - lens() * 0.5).clamp(0.0, (w() - lens()).max(0.0)),
                (y - lens() * 0.5).clamp(0.0, (h() - lens()).max(0.0)),
            )
        };
        let cancel_hold = move || {
            if let Some(id) = timer.get_untracked() {
                clock::cancel(id);
                timer.set(None);
            }
            origin.set(None);
        };
        gui::watch(
            move || interaction.focus_visible(),
            move |focus, _| {
                if *focus {
                    dismissed.set(false);
                    key.set((0.5, 0.5));
                    direct.set(true);
                }
            },
        );
        let keys = move |event: &gui::KeyEvent| {
            if event.is(NamedKey::Escape) {
                dismissed.set(true);
                return true;
            }
            let direction = if event.is(NamedKey::ArrowLeft) {
                Some((-1.0, 0.0))
            } else if event.is(NamedKey::ArrowRight) {
                Some((1.0, 0.0))
            } else if event.is(NamedKey::ArrowUp) {
                Some((0.0, -1.0))
            } else if event.is(NamedKey::ArrowDown) {
                Some((0.0, 1.0))
            } else {
                None
            };
            if let Some((x, y)) = direction {
                direct.set(true);
                dismissed.set(false);
                let amount = if event.modifiers.shift { 40.0 } else { 8.0 };
                let (w, h) = gui::untrack(|| (w(), h()));
                key.update(|(a, b)| {
                    *a = unit(*a + x * amount / w);
                    *b = unit(*b + y * amount / h);
                });
                return true;
            }
            let plus = event.text.as_deref() == Some("+") || event.text.as_deref() == Some("=");
            if plus || event.text.as_deref() == Some("-") {
                let next = data.with_untracked(|p| zoom_step(&p.zoom_levels, gui::untrack(zoomed), plus));
                if let Some(next) = next {
                    zoom.set(next);
                }
                return true;
            }
            false
        };
        div()
            .named("loupe")
            .width(w)
            .height(h)
            .position(Position::Relative)
            .role(Role::Group)
            .aria_label(move || Some(data.with(|p| format!("{}, magnifier", p.alt))))
            .aria_description(move || data.with(|p| p.hint.clone()))
            .focusable()
            .tab_stop(move || source.with(Option::is_some))
            .interaction(interaction)
            .on_key_down(keys)
            .on_hover(move |over| {
                if !over {
                    pointer.set(None);
                }
            })
            .on_pointer_move(move |event| {
                if !holding.get_untracked() && origin.with_untracked(Option::is_none) {
                    pointer.set(Some((
                        unit((event.x - event.bounds.x) / event.bounds.width.max(1.0)),
                        unit((event.y - event.bounds.y) / event.bounds.height.max(1.0)),
                    )));
                    direct.set(false);
                    dismissed.set(false);
                }
            })
            .on_drag(move |ev| {
                if ev.kind != PointerKind::Touch {
                    return;
                }
                let local = (
                    unit((ev.x - ev.bounds.x) / ev.bounds.width.max(1.0)),
                    unit((ev.y - ev.bounds.y) / ev.bounds.height.max(1.0)),
                );
                match ev.phase {
                    DragPhase::Start => {
                        cancel_hold();
                        origin.set(Some((ev.x, ev.y)));
                        timer.set(Some(clock::after(Duration::from_millis(300), move || {
                            timer.set(None);
                            holding.set(true);
                            pointer.set(Some(local));
                            dismissed.set(false);
                            direct.set(false);
                        })));
                    }
                    DragPhase::Move => {
                        if holding.get_untracked() {
                            gui::interact::claim_press();
                            pointer.set(Some(local));
                        } else if origin
                            .get_untracked()
                            .is_some_and(|(x, y)| (ev.x - x).hypot(ev.y - y) > primitives::carousel::CLICK_SLOP)
                        {
                            cancel_hold();
                        }
                    }
                    DragPhase::End | DragPhase::Cancel => {
                        cancel_hold();
                        holding.set(false);
                        pointer.set(None);
                    }
                }
            })
            .child(decoded_photo(move || source.get(), w, h, || 1.0))
            .child(show(shown, move || {
                let opened_by_key = direct.get_untracked();
                let scope = div()
                    .named("loupe-lens")
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .width(lens)
                    .height(lens)
                    .overflow(Overflow::Hidden)
                    .border(1.0)
                    .border_color(move || c.get().border_strong)
                    .radius(move || {
                        if data.with(|p| p.shape == LoupeShape::Circle) {
                            lens() * 0.5
                        } else {
                            c.get().radius.sm
                        }
                    })
                    .translate_x(move || Calc::px(target().0))
                    .translate_y(move || Calc::px(target().1))
                    .aria_hidden(true)
                    .pass_through()
                    .child(
                        div()
                            .position(Position::Absolute)
                            .left(move || lens() * 0.5 - point().0 * w() * zoomed())
                            .top(move || lens() * 0.5 - point().1 * h() * zoomed())
                            .child(decoded_photo(
                                move || source.get(),
                                move || w() * zoomed(),
                                move || h() * zoomed(),
                                || 1.0,
                            )),
                    )
                    .child(show(
                        move || zoomed() >= data.with(|p| size(p.grid_from, 8.0)),
                        move || {
                            canvas(move || {
                                let n = lens();
                                let Some((columns, rows)) =
                                    source.with(|image| image.as_ref().map(gui::ImageSource::size))
                                else {
                                    return Vec::new();
                                };
                                let (u, v) = point();
                                let zoom = zoomed();
                                let (width, height) = (w() * zoom, h() * zoom);
                                let ink = c.get().bg.opacity(0.23);
                                let mut lines = Vec::new();
                                for (extent, origin, pixels, vertical) in
                                    [(width, u, columns, true), (height, v, rows, false)]
                                {
                                    let pitch = extent / count_float(pixels.max(1));
                                    if pitch < 3.0 {
                                        continue;
                                    }
                                    let edge = n * 0.5 - origin * extent;
                                    let end = (edge + extent).min(n);
                                    let mut line = edge.max(0.0) + (edge - edge.max(0.0)).rem_euclid(pitch);
                                    while line <= end && lines.len() < 260 {
                                        let path = if vertical {
                                            PathBuilder::default().move_to(line, 0.0).line_to(line, n)
                                        } else {
                                            PathBuilder::default().move_to(0.0, line).line_to(n, line)
                                        };
                                        lines.push(stroke(path, ink, 0.7, None));
                                        line += pitch;
                                    }
                                }
                                lines
                            })
                            .position(Position::Absolute)
                            .top(0.0)
                            .left(0.0)
                            .width(lens)
                            .height(lens)
                            .aria_hidden(true)
                        },
                    ));
                if opened_by_key {
                    scope
                } else {
                    scope
                        .animation(crate::motion::enter(crate::motion::FAST))
                        .exit_animation(crate::motion::exit(crate::motion::PRESS))
                }
            }))
            .child(
                div().aria_live(Live::Polite).width(0.0).height(0.0).child(
                    text_bound(move || {
                        if shown() {
                            format!("{:.0}× magnification", zoomed())
                        } else {
                            String::new()
                        }
                    })
                    .opacity(0.0),
                ),
            )
    })
    .into_element()
}
